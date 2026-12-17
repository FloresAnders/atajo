use atajo_platform::{PlatformError, PlatformResult};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("Atajo");

pub fn set(enabled: bool) -> PlatformResult {
    let mut key = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(registry_error("abrir el registro de Windows", status));
    }

    let result = if enabled {
        write_command(key)
    } else {
        let deleted = unsafe { RegDeleteValueW(key, VALUE_NAME) };
        if deleted == ERROR_FILE_NOT_FOUND {
            ERROR_SUCCESS
        } else {
            deleted
        }
    };
    unsafe {
        let _ = RegCloseKey(key);
    }

    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(registry_error("actualizar el arranque con Windows", result))
    }
}

fn write_command(key: HKEY) -> WIN32_ERROR {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(_) => return WIN32_ERROR(1),
    };
    let command = format!("\"{}\"", exe.display());
    let bytes: Vec<u8> = command
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    unsafe { RegSetValueExW(key, VALUE_NAME, None, REG_SZ, Some(&bytes)) }
}

fn registry_error(action: &str, status: WIN32_ERROR) -> PlatformError {
    PlatformError::new(format!(
        "No pude {action} (código {}). Cerrá y volvé a abrir Atajo; si sigue igual, ejecutalo como administrador.",
        status.0
    ))
}
