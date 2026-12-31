//! Only the short-lived Windows Update worker needs administrator privileges.
//! Its entire input is an update GUID and revision. There is no file, URL,
//! command, or "silent" mode. Revalidation and consent happen in that process.
use crate::updates;
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, WAIT_OBJECT_0},
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
                CoCreateInstance, CoInitializeEx, CoUninitialize,
            },
            Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        },
        UI::{
            Shell::{
                CLSID_ProgressDialog, IProgressDialog, IsUserAnAdmin, PROGDLG_MARQUEEPROGRESS,
                PROGDLG_NOCANCEL, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::{MB_ICONERROR, MB_SETFOREGROUND, MessageBoxW, SW_SHOWNORMAL},
        },
    },
    core::{HSTRING, Owned, PCWSTR, w},
};

const INSTALLED: u32 = 0xDE01;
const RESTART: u32 = 0xDE02;
const DECLINED: u32 = 0xDE03;
const FAILED: u32 = 0xDE04;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Installed,
    Restart,
    Canceled,
    Failed(String),
}

fn outcome(status: u32) -> Outcome {
    match status {
        INSTALLED => Outcome::Installed,
        RESTART => Outcome::Restart,
        DECLINED => Outcome::Canceled,
        FAILED => {
            Outcome::Failed("The update did not complete. Check again before retrying.".into())
        }
        _ => Outcome::Failed("The installer closed unexpectedly. Check your devices again.".into()),
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: created on this thread only after successful CoInitializeEx.
        unsafe { CoUninitialize() };
    }
}

/// Execute on a fresh background thread to keep the main window responsive.
pub fn request(id: &str, revision: i32) -> Outcome {
    if !updates::valid_identity(id, revision) {
        return Outcome::Failed("Invalid update. Check again.".into());
    }
    let Ok(path) = std::env::current_exe() else {
        return Outcome::Failed("Cannot locate DriverDeck. Reopen the application.".into());
    };
    let file = HSTRING::from(path.as_os_str());
    let args = HSTRING::from(format!("--install {id} {revision}"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the path and validated arguments are NUL-terminated and live
    // until the synchronous shell call returns. Owned closes hProcess once.
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return Outcome::Failed("Windows could not start the installer.".into());
        }
        let _guard = Apartment;
        if let Err(err) = ShellExecuteExW(&mut info) {
            return if err.code() == ERROR_CANCELLED.to_hresult() {
                Outcome::Canceled
            } else {
                Outcome::Failed(format!(
                    "Could not request administrator approval (0x{:08X}).",
                    err.code().0
                ))
            };
        }
        // Do not wait indefinitely on a thread with an active STA.
        drop(_guard);
        if info.hProcess.is_invalid() {
            return outcome(0);
        }
        let process = Owned::new(info.hProcess);
        let mut code = 0;
        if WaitForSingleObject(*process, INFINITE) == WAIT_OBJECT_0
            && GetExitCodeProcess(*process, &mut code).is_ok()
        {
            outcome(code)
        } else {
            outcome(0)
        }
    }
}

pub fn alert(message: &str) {
    // SAFETY: MessageBoxW only borrows these strings for the duration of the call.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("DriverDeck"),
            MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

pub fn worker(id: &str, revision: i32) -> i32 {
    // SAFETY: this entry point runs before UI initialization. COM objects are
    // used on this thread only and released before uninitializing the apartment.
    unsafe {
        if !updates::valid_identity(id, revision) || !IsUserAnAdmin().as_bool() {
            return FAILED as i32;
        }
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            alert("Unable to start Windows Update.");
            return FAILED as i32;
        }
        let _guard = Apartment;
        let dialog: Option<IProgressDialog> =
            CoCreateInstance(&CLSID_ProgressDialog, None, CLSCTX_INPROC_SERVER).ok();
        if let Some(d) = &dialog {
            let _ = d.SetTitle(w!("DriverDeck  |  Windows Update"));
            let _ =
                d.StartProgressDialog(None, None, PROGDLG_MARQUEEPROGRESS | PROGDLG_NOCANCEL, None);
        }
        let result = updates::install(id, revision, |step| {
            if let Some(d) = &dialog {
                let _ = d.SetLine(1, &HSTRING::from(step), false, None);
            }
        });
        if let Some(d) = dialog {
            let _ = d.StopProgressDialog();
        }
        match result {
            Ok(true) => RESTART as i32,
            Ok(false) => INSTALLED as i32,
            Err(msg) if msg == "Canceled." => DECLINED as i32,
            Err(msg) => {
                alert(&msg);
                FAILED as i32
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_success_codes_report_installation() {
        assert!(matches!(outcome(0), Outcome::Failed(_)));
        assert!(matches!(outcome(1), Outcome::Failed(_)));
        assert_eq!(outcome(DECLINED), Outcome::Canceled);
        assert_eq!(outcome(RESTART), Outcome::Restart);
        assert_eq!(outcome(INSTALLED), Outcome::Installed);
    }
}
