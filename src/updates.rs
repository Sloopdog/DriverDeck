//! Windows Update Agent (WUA) calls stay inside the worker's COM apartment.
//! Only plain Rust values leave it. The PC's configured update service is used.

use windows::{
    Win32::{
        Foundation::{E_ACCESSDENIED, SYSTEMTIME, VARIANT_FALSE, VARIANT_TRUE},
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            Ole::VarUI8FromDec,
            UpdateAgent::*,
            Variant::VariantTimeToSystemTime,
        },
        UI::WindowsAndMessaging::{
            IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO,
            MessageBoxW,
        },
    },
    core::{BSTR, Error, GUID, HSTRING, Interface, w},
};

#[derive(Clone)]
pub struct Offer {
    pub id: String,
    pub revision: i32,
    pub title: String,
    pub model: String,
    pub provider: String,
    pub class: String,
    pub hardware_id: String,
    pub date: String,
    /// Maximum download size in bytes, or zero if unavailable.
    pub size: u64,
    pub optional: bool,
}

// WUA implicitly adds DeploymentAction='Installation' when it is omitted.
// Include its optional counterpart explicitly without matching uninstallations.
const DRIVERS: &str = "(Type='Driver' and IsInstalled=0 and IsHidden=0 and DeploymentAction='Installation') or \
     (Type='Driver' and IsInstalled=0 and IsHidden=0 and DeploymentAction='OptionalInstallation')";

pub fn valid_identity(id: &str, revision: i32) -> bool {
    revision > 0 && GUID::try_from(id).is_ok_and(|guid| guid != GUID::zeroed())
}

#[derive(Debug)]
struct Failure(String);
type Outcome<T> = Result<T, Failure>;

impl From<Error> for Failure {
    fn from(err: Error) -> Self {
        // Do not include COM error text, which may contain local paths or server names.
        let reason = match err.code() {
            WU_E_NO_CONNECTION | WU_E_PT_ENDPOINT_UNREACHABLE => {
                "Windows Update is unreachable. Check your connection and retry"
            }
            WU_E_WU_DISABLED | WU_E_USER_ACCESS_DISABLED | WU_E_CALL_CANCELLED_BY_POLICY => {
                "Windows Update is disabled or restricted by policy"
            }
            WU_E_INSTALL_NOT_ALLOWED | WU_E_OPERATIONINPROGRESS => {
                "Windows Update is busy. Try again when it finishes"
            }
            E_ACCESSDENIED => {
                "Windows denied access. Check administrator permissions and update policy"
            }
            _ => "Windows Update could not finish. Check your connection and try again",
        };
        Self(format!("{reason} (0x{:08X}).", err.code().0))
    }
}

fn with_session<T>(run: impl FnOnce(&IUpdateSession) -> Outcome<T>) -> Outcome<T> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: Created only after successful initialization on this same thread.
            unsafe { CoUninitialize() };
        }
    }
    // SAFETY: The session and all owned interfaces drop before the guard.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _apartment = Apartment;
        let session: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER)?;
        session.SetClientApplicationID(&BSTR::from("DriverDeck"))?;
        run(&session)
    }
}

fn iso_date(date: f64) -> String {
    let mut time = SYSTEMTIME::default();
    // SAFETY: The output pointer is valid and writable for the call.
    if !date.is_finite() || date <= 0.0 || unsafe { VariantTimeToSystemTime(date, &mut time) } == 0
    {
        return String::new();
    }
    format!("{:04}-{:02}-{:02}", time.wYear, time.wMonth, time.wDay)
}

fn eligible(kind: UpdateType, action: DeploymentAction, installed: bool, hidden: bool) -> bool {
    kind == utDriver
        && (action == daInstallation || action == daOptionalInstallation)
        && !installed
        && !hidden
}

fn offer(update: &IUpdate) -> Outcome<Option<Offer>> {
    // SAFETY: WUA supplied this interface on the current COM thread. Calls
    // return owned values, and the DECIMAL lives through the size conversion.
    unsafe {
        let action = update.DeploymentAction()?;
        if !eligible(
            update.Type()?,
            action,
            update.IsInstalled()?.as_bool(),
            update.IsHidden()?.as_bool(),
        ) {
            return Ok(None);
        }
        let identity = update.Identity()?;
        let id = identity.UpdateID()?.to_string();
        let revision = identity.RevisionNumber()?;
        let title = update.Title()?.to_string();
        if !valid_identity(&id, revision) || title.trim().is_empty() || title.contains('\0') {
            return Err(Failure(
                "Windows Update returned incomplete driver details. Scan again.".into(),
            ));
        }

        let driver = update.cast::<IWindowsDriverUpdate>()?;
        let optional = action == daOptionalInstallation
            || update
                .cast::<IWindowsDriverUpdate3>()
                .and_then(|u| u.BrowseOnly())
                .map_or(true, |v| v.as_bool());
        Ok(Some(Offer {
            id,
            revision,
            title,
            model: driver.DriverModel().unwrap_or_default().to_string(),
            provider: driver.DriverProvider().unwrap_or_default().to_string(),
            class: driver.DriverClass().unwrap_or_default().to_string(),
            hardware_id: driver.DriverHardwareID().unwrap_or_default().to_string(),
            date: iso_date(driver.DriverVerDate().unwrap_or_default()),
            size: update
                .MaxDownloadSize()
                .and_then(|n| VarUI8FromDec(&n))
                .unwrap_or_default(),
            optional,
        }))
    }
}

fn candidates(session: &IUpdateSession, online: bool) -> Outcome<Vec<(Offer, IUpdate)>> {
    // SAFETY: All WUA calls are synchronous on the session's COM thread.
    unsafe {
        let searcher = session.CreateUpdateSearcher()?;
        searcher.SetOnline(if online { VARIANT_TRUE } else { VARIANT_FALSE })?;
        let result = searcher.Search(&BSTR::from(DRIVERS))?;
        if result.ResultCode()? != orcSucceeded {
            let warnings = result.Warnings()?;
            if warnings.Count()? > 0 {
                let code = warnings.get_Item(0)?.HResult()?;
                if code == WU_E_PT_ENDPOINT_UNREACHABLE.0 {
                    return Err(Failure("Windows Update is unreachable (0x80240438). Check your connection and retry.".into()));
                }
                return Err(Failure(format!(
                    "Windows Update returned an incomplete scan (0x{code:08X}). Try again."
                )));
            }
            return Err(Failure(
                "Windows Update returned an incomplete scan. Try again.".into(),
            ));
        }
        let updates = result.Updates()?;
        let mut found = Vec::new();
        for index in 0..updates.Count()? {
            let update = updates.get_Item(index)?;
            if let Some(details) = offer(&update)? {
                found.push((details, update));
            }
        }
        Ok(found)
    }
}

/// Read-only online search. No updates are downloaded, accepted or installed.
pub fn scan(online: bool) -> Result<Vec<Offer>, String> {
    with_session(|session| {
        Ok(candidates(session, online)?
            .into_iter()
            .map(|(o, _)| o)
            .collect())
    })
    .map_err(|err| err.0)
}

fn ask(text: &str) -> Outcome<()> {
    // SAFETY: Both strings remain valid through the synchronous modal call.
    let choice = unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("DriverDeck  |  Windows Update"),
            MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST,
        )
    };
    if choice == IDYES {
        Ok(())
    } else {
        Err(Failure("Canceled.".into()))
    }
}

// Message boxes do not scroll. Keep the entire license readable, including
// non-English terms and long paragraphs, without writing it to a file.
fn license_pages(text: &str) -> Vec<&str> {
    let mut pages = Vec::new();
    let (mut start, mut chars, mut lines) = (0, 0, 0);
    for (i, c) in text.char_indices() {
        if lines >= 10 || (chars >= 600 && c.is_whitespace()) || chars >= 680 {
            pages.push(&text[start..i]);
            (start, chars, lines) = (i, 0, 0);
        }
        lines += usize::from(c == '\n');
        chars += 1;
    }
    if start < text.len() {
        pages.push(&text[start..]);
    }
    pages
}

fn confirm(details: &Offer, update: &IUpdate) -> Outcome<()> {
    let kind = if details.optional {
        "Optional driver"
    } else {
        "Driver"
    };
    let caution = if details.class.eq_ignore_ascii_case("firmware")
        || details.title.to_ascii_lowercase().contains("firmware")
    {
        "This package may change device firmware. Keep the PC plugged in and do not interrupt it."
    } else {
        "The device may stop working briefly. A restart may be needed."
    };
    ask(&format!(
        "{kind} from Windows Update\n\n{}\n\n{caution}\n\nDownload and install this update?",
        details.title
    ))?;

    // SAFETY: This is the revalidated local WUA object shown above. Never
    // accept terms without a separate explicit yes after all pages are shown.
    unsafe {
        if !update.EulaAccepted()?.as_bool() {
            let license = update.EulaText()?.to_string();
            if license.trim().is_empty() || license.contains('\0') {
                return Err(Failure(
                    "The license terms could not be displayed. Installation stopped.".into(),
                ));
            }
            let pages = license_pages(&license);
            for (index, page) in pages.iter().enumerate() {
                let next = if index + 1 < pages.len() {
                    "Continue to the next page?"
                } else {
                    "Accept these terms and proceed with installation?"
                };
                ask(&format!(
                    "License terms ({} of {})\n\n{page}\n\n{next}",
                    index + 1,
                    pages.len()
                ))?;
            }
            update.AcceptEula()?;
        }
    }
    Ok(())
}

fn ready(installer: &IUpdateInstaller) -> Outcome<()> {
    // SAFETY: Called on the session thread before any Install call.
    unsafe {
        if installer.IsBusy()?.as_bool() {
            return Err(Failure(
                "Another update is in progress. Try again when it finishes.".into(),
            ));
        }
        if installer.RebootRequiredBeforeInstallation()?.as_bool() {
            return Err(Failure(
                "Windows needs a restart first. Restart, then check again.".into(),
            ));
        }
    }
    Ok(())
}

// WUA can succeed at the COM call while reporting a failed individual
// update, or a partial result for a bundled package. Check both levels.
fn check_result(
    step: &str,
    overall: (OperationResultCode, i32),
    item: (OperationResultCode, i32),
    reboot: bool,
) -> Outcome<()> {
    for (status, code) in [item, overall] {
        if status != orcSucceeded || code < 0 {
            let restart = if reboot {
                " Restart Windows before retrying."
            } else {
                ""
            };
            return Err(Failure(format!(
                "{step} did not finish successfully (Windows Update result {}, 0x{code:08X}).{restart}",
                status.0
            )));
        }
    }
    Ok(())
}

fn install_one(
    session: &IUpdateSession,
    details: &Offer,
    update: &IUpdate,
    progress: impl Fn(&str),
) -> Outcome<bool> {
    // SAFETY: All interfaces belong to this apartment. The new collection
    // contains exactly this one driver throughout download and installation.
    unsafe {
        let installer = session.CreateUpdateInstaller()?;
        ready(&installer)?;
        progress("Waiting for your confirmation");
        confirm(details, update)?;
        let selected: IUpdateCollection =
            CoCreateInstance(&UpdateCollection, None, CLSCTX_INPROC_SERVER)?;
        selected.Add(update)?;
        if !update.IsDownloaded()?.as_bool() {
            progress("Downloading from Windows Update");
            let downloader = session.CreateUpdateDownloader()?;
            downloader.SetUpdates(&selected)?;
            let result = downloader.Download()?;
            let item = result.GetUpdateResult(0)?;
            check_result(
                "Download",
                (result.ResultCode()?, result.HResult()?),
                (item.ResultCode()?, item.HResult()?),
                false,
            )?;
            if !update.IsDownloaded()?.as_bool() {
                return Err(Failure(
                    "Windows has not finished downloading this driver. Try again.".into(),
                ));
            }
        }
        progress("Installing the selected driver");
        installer.SetUpdates(&selected)?;
        ready(&installer)?;
        let result = installer.Install()?;
        let item = result.GetUpdateResult(0)?;
        let reboot = result.RebootRequired()?.as_bool() || item.RebootRequired()?.as_bool();
        check_result(
            "Installation",
            (result.ResultCode()?, result.HResult()?),
            (item.ResultCode()?, item.HResult()?),
            reboot,
        )?;
        Ok(reboot)
    }
}

/// Called in the elevated worker. Returns whether Windows requests a restart.
pub fn install(id: &str, revision: i32, progress: impl Fn(&str)) -> Result<bool, String> {
    if !valid_identity(id, revision) {
        return Err("Invalid update identity. Scan again.".into());
    }
    progress("Checking that this driver is still available");
    with_session(|session| {
        // Repeat the same search under elevation. Never interpolate command
        // line input into WUA criteria or substitute a newer revision.
        let (details, update) = candidates(session, true)?
            .into_iter()
            .find(|(o, _)| o.id.eq_ignore_ascii_case(id) && o.revision == revision)
            .ok_or_else(|| Failure("This version is no longer offered. Scan again.".into()))?;
        install_one(session, &details, &update, progress)
    })
    .map_err(|err| err.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_canonical_ids_with_a_revision() {
        let id = "01234567-89ab-cdef-ABCD-0123456789ab";
        assert!(valid_identity(id, 1));
        for bad in [
            "",
            "00000000-0000-0000-0000-000000000000",
            &format!("{id} --other"),
            &id[1..],
        ] {
            assert!(!valid_identity(bad, 1));
        }
        assert!(!valid_identity(id, 0));
        assert!(!valid_identity(id, -1));
        assert!(install("invalid", 1, |_| panic!("Unexpected WUA request")).is_err());
    }

    #[test]
    fn only_visible_pending_driver_installations_are_eligible() {
        for action in [daInstallation, daOptionalInstallation] {
            assert!(eligible(utDriver, action, false, false));
            assert!(!eligible(utSoftware, action, false, false));
            assert!(!eligible(utDriver, action, true, false));
            assert!(!eligible(utDriver, action, false, true));
        }
        for action in [daUninstallation, daDetection, daNone] {
            assert!(!eligible(utDriver, action, false, false));
        }
    }

    #[test]
    fn partial_or_failed_results_cannot_advance() {
        let ok = (orcSucceeded, 0);
        assert!(check_result("Download", ok, ok, false).is_ok());
        for bad in [
            (orcAborted, 0),
            (orcFailed, -1),
            (orcSucceededWithErrors, 0),
            (orcSucceeded, -1),
        ] {
            assert!(check_result("Download", ok, bad, false).is_err());
            assert!(check_result("Download", bad, ok, false).is_err());
        }
        let error = check_result("Installation", ok, (orcFailed, -1), true).unwrap_err();
        assert!(error.0.contains("Restart"));
        assert!(error.0.contains("0xFFFFFFFF"));
    }

    #[test]
    fn complete_unicode_license_is_shown() {
        let text = format!(
            "{}{}",
            "Terms and conditions\r\n".repeat(45),
            "例".repeat(1800)
        );
        let pages = license_pages(&text);
        assert!(pages.len() > 1);
        assert!(
            pages
                .iter()
                .all(|p| p.chars().count() <= 680 && p.lines().count() <= 10)
        );
        assert_eq!(pages.concat(), text);
    }

    #[test]
    fn date_uses_ole_epoch_without_a_timezone_shift() {
        assert_eq!(iso_date(25569.0), "1970-01-01");
        assert_eq!(iso_date(0.0), "");
        assert_eq!(iso_date(f64::NAN), "");
    }
}
