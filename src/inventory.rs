//! Read-only inventory of all present Windows Plug and Play devices.

use windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::{
                CM_DEVNODE_STATUS_FLAGS, CM_Get_DevNode_Status, CM_PROB, CR_SUCCESS,
                DIGCF_ALLCLASSES, DIGCF_PRESENT, DN_HAS_PROBLEM, HDEVINFO, SP_DEVINFO_DATA,
                SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDevicePropertyW,
            },
            Properties::{
                DEVPKEY_Device_Class, DEVPKEY_Device_CompatibleIds, DEVPKEY_Device_DeviceDesc,
                DEVPKEY_Device_DriverDate, DEVPKEY_Device_DriverDesc,
                DEVPKEY_Device_DriverProvider, DEVPKEY_Device_DriverVersion,
                DEVPKEY_Device_HardwareIds, DEVPROP_TYPE_FILETIME, DEVPROP_TYPE_STRING,
                DEVPROP_TYPE_STRING_LIST, DEVPROPTYPE,
            },
        },
        Foundation::{
            DEVPROPKEY, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, FILETIME, SYSTEMTIME,
        },
        System::Time::FileTimeToSystemTime,
    },
    core::{Owned, PCWSTR},
};

#[derive(Clone)]
pub struct Device {
    pub name: String,
    pub class: String,
    pub provider: String,
    pub version: String,
    pub date: String,
    /// Only for local matching. Never display or log hardware or compatible IDs.
    pub hardware_ids: Vec<String>,
    pub problem: Option<u32>,
}

pub fn scan() -> Result<Vec<Device>, String> {
    // SAFETY: No class filter, enumerator, or window. Owned calls
    // SetupDiDestroyDeviceInfoList once, including on an enumeration error.
    let set = unsafe {
        let handle =
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
                .map_err(|e| {
                    format!(
                        "Could not open the Windows device list ({:#010X}).",
                        e.code().0
                    )
                })?;
        Owned::new(handle)
    };
    let mut devices = Vec::new();
    for index in 0.. {
        let mut data = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        // SAFETY: set is live and data is writable with the required size.
        match unsafe { SetupDiEnumDeviceInfo(*set, index, &mut data) } {
            Ok(()) => devices.push(Node { set: &set, data }.read()),
            Err(e) if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() => break,
            Err(e) => {
                return Err(format!(
                    "Could not finish reading devices ({:#010X}).",
                    e.code().0
                ));
            }
        }
    }
    // Show hardware-specific drivers before generic endpoint and software nodes.
    devices.sort_by_cached_key(|d| {
        let group = match d.class.to_ascii_lowercase().as_str() {
            "display" => 0,
            "net" | "media" | "camera" | "bluetooth" | "scsiadapter"
                if !d.provider.starts_with("Microsoft") =>
            {
                1
            }
            _ if !d.provider.is_empty() && !d.provider.starts_with("Microsoft") => 2,
            _ => 3,
        };
        (group, d.name.to_lowercase())
    });
    Ok(devices)
}

struct Node<'a> {
    set: &'a Owned<HDEVINFO>,
    data: SP_DEVINFO_DATA,
}

impl Node<'_> {
    fn read(&self) -> Device {
        // Prefer the INF's description. Friendly names can contain user input.
        let name = self
            .text(DEVPKEY_Device_DeviceDesc)
            .or_else(|| self.text(DEVPKEY_Device_DriverDesc))
            .unwrap_or_else(|| "Unknown device".into());
        let hardware_ids = [DEVPKEY_Device_HardwareIds, DEVPKEY_Device_CompatibleIds]
            .into_iter()
            .filter_map(|key| self.property(key, DEVPROP_TYPE_STRING_LIST))
            .flat_map(|bytes| decode_strings(&bytes))
            .collect();
        Device {
            name,
            class: self
                .text(DEVPKEY_Device_Class)
                .unwrap_or_else(|| "Other".into()),
            provider: self.text(DEVPKEY_Device_DriverProvider).unwrap_or_default(),
            version: self.text(DEVPKEY_Device_DriverVersion).unwrap_or_default(),
            date: self
                .property(DEVPKEY_Device_DriverDate, DEVPROP_TYPE_FILETIME)
                .and_then(|bytes| driver_date(&bytes))
                .unwrap_or_default(),
            hardware_ids,
            problem: self.problem(),
        }
    }

    fn problem(&self) -> Option<u32> {
        let mut status = CM_DEVNODE_STATUS_FLAGS::default();
        let mut problem = CM_PROB::default();
        // SAFETY: Both outputs are writable. DevInst came from this device set.
        let result =
            unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, self.data.DevInst, 0) };
        (result == CR_SUCCESS && status.contains(DN_HAS_PROBLEM) && problem.0 != 0)
            .then_some(problem.0)
    }

    fn text(&self, key: DEVPROPKEY) -> Option<String> {
        let bytes = self.property(key, DEVPROP_TYPE_STRING)?;
        decode_strings(&bytes).into_iter().next()
    }

    // Missing properties are normal, especially for devices with no driver.
    fn property(&self, key: DEVPROPKEY, expected: DEVPROPTYPE) -> Option<Vec<u8>> {
        let mut ty = DEVPROPTYPE::default();
        let mut size = 0;
        let mut bytes = vec![0; 256];
        loop {
            // SAFETY: data belongs to the live set. Output pointers and the
            // supplied buffer remain valid for this synchronous call.
            let result = unsafe {
                SetupDiGetDevicePropertyW(
                    **self.set,
                    &self.data,
                    &key,
                    &mut ty,
                    Some(&mut bytes),
                    Some(&mut size),
                    0,
                )
            };
            let len = size as usize;
            match result {
                Ok(()) if ty == expected && len <= bytes.len() => {
                    bytes.truncate(len);
                    return Some(bytes);
                }
                Err(e)
                    if e.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult()
                        && len > bytes.len()
                        && len <= 1024 * 1024 =>
                {
                    bytes.resize(len, 0)
                }
                _ => return None,
            }
        }
    }
}

// A Windows string list contains NUL-separated UTF-16 strings followed by
// an empty string. A single property string uses the same first terminator.
fn decode_strings(bytes: &[u8]) -> Vec<String> {
    let (pairs, trailing) = bytes.as_chunks::<2>();
    if !trailing.is_empty() {
        return Vec::new();
    }
    let units: Vec<_> = pairs.iter().copied().map(u16::from_le_bytes).collect();
    units
        .split(|&unit| unit == 0)
        .take_while(|part| !part.is_empty())
        .map(|part| String::from_utf16_lossy(part).trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect()
}

fn driver_date(bytes: &[u8]) -> Option<String> {
    let ticks = u64::from_le_bytes(bytes.try_into().ok()?);
    if ticks == 0 {
        return None;
    }
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut time = SYSTEMTIME::default();
    // SAFETY: Both structs are valid for this call. Keep the INF date in UTC.
    unsafe { FileTimeToSystemTime(&file, &mut time) }.ok()?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        time.wYear, time.wMonth, time.wDay
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_every_id_and_stops_at_double_nul() {
        let input: Vec<u8> = "Example\\α\0Example\\β\0\0ignored\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode_strings(&input), ["Example\\α", "Example\\β"]);
        assert!(decode_strings(&[0, 0, 0, 0]).is_empty());
    }

    #[test]
    fn date_is_utc_and_missing_values_are_absent() {
        let epoch = 116_444_736_000_000_000_u64.to_le_bytes();
        assert_eq!(driver_date(&epoch).as_deref(), Some("1970-01-01"));
        assert!(driver_date(&[0; 8]).is_none());
        assert!(driver_date(&[1; 4]).is_none());
    }
}
