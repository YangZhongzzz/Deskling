pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "qingge-pet";

pub fn run_value_from_path(path: &str) -> String {
    format!("\"{}\"", path.replace('"', "\"\""))
}

#[cfg(windows)]
pub fn set_auto_start(enabled: bool) -> Result<(), String> {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HINSTANCE};
    use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
    };
    use windows::core::PCWSTR;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(HINSTANCE::default(), &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return Err("failed to get executable path".to_string());
    }
    let path = String::from_utf16_lossy(&buf[..len]);
    let value = run_value_from_path(&path);

    let subkey = wide(RUN_KEY);
    let value_name = wide(RUN_VALUE);

    if enabled {
        let mut hkey = HKEY::default();
        let err = unsafe {
            RegCreateKeyW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                &mut hkey,
            )
        };
        if err != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyW failed: {}", err.0));
        }
        let value_wide = wide(&value);
        let bytes: &[u8] = unsafe {
            std::slice::from_raw_parts(value_wide.as_ptr() as *const u8, value_wide.len() * 2)
        };
        let err = unsafe {
            RegSetValueExW(
                hkey,
                PCWSTR(value_name.as_ptr()),
                0,
                REG_SZ,
                Some(bytes),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if err != ERROR_SUCCESS {
            return Err(format!("RegSetValueExW failed: {}", err.0));
        }
        Ok(())
    } else {
        let mut hkey = HKEY::default();
        let err = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_SET_VALUE | KEY_QUERY_VALUE,
                &mut hkey,
            )
        };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if err != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW failed: {}", err.0));
        }
        let err = unsafe { RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr())) };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if err == ERROR_FILE_NOT_FOUND || err == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed: {}", err.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_value_quotes_and_escapes() {
        assert_eq!(
            run_value_from_path(r#"C:\Program Files\Qingge\qingge-pet.exe"#),
            "\"C:\\Program Files\\Qingge\\qingge-pet.exe\""
        );
        assert_eq!(
            run_value_from_path(r"C:\Qingge\qingge-pet.exe"),
            "\"C:\\Qingge\\qingge-pet.exe\""
        );
    }
}
