use std::io::ErrorKind;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

use crate::core::logger::log_entry;

pub fn get_predef_key(hive: &str) -> Option<RegKey> {
    match hive {
        "HKLM" => Some(RegKey::predef(HKEY_LOCAL_MACHINE)),
        "HKCU" => Some(RegKey::predef(HKEY_CURRENT_USER)),
        _ => None,
    }
}

/// Đọc thông tin khóa Registry để phục vụ sao lưu trước khi can thiệp
pub fn read_registry_snapshot(
    hive: &str,
    subkey: &str,
    value_name: &str,
) -> (bool, Option<String>, String) {
    let predef = match get_predef_key(hive) {
        Some(k) => k,
        None => return (false, None, "None".to_string()),
    };

    let key = match predef.open_subkey_with_flags(subkey, KEY_READ) {
        Ok(k) => k,
        Err(_) => return (false, None, "None".to_string()),
    };

    // Kiểm tra DWORD trước
    if let Ok(dw) = key.get_value::<u32, _>(value_name) {
        return (true, Some(dw.to_string()), "DWORD".to_string());
    }

    // Kiểm tra String (SZ)
    if let Ok(s) = key.get_value::<String, _>(value_name) {
        return (true, Some(s), "SZ".to_string());
    }

    // Key tồn tại nhưng giá trị value_name chưa tồn tại
    (true, None, "None".to_string())
}

/// Ghi giá trị DWORD vào Registry
pub fn set_registry_dword(
    hive: &str,
    subkey: &str,
    value_name: &str,
    value: u32,
    dry_run: bool,
) -> Result<(), String> {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!(
                "[Dry-Run] Ghi DWORD {}\\{} -> {} = {}",
                hive, subkey, value_name, value
            ),
        );
        return Ok(());
    }

    let predef = get_predef_key(hive)
        .ok_or_else(|| format!("Hive không hợp lệ: {}", hive))?;

    let (key, _) = predef
        .create_subkey_with_flags(subkey, KEY_WRITE)
        .map_err(|e| format!("Lỗi mở/tạo subkey {}\\{}: {}", hive, subkey, e))?;

    key.set_value(value_name, &value)
        .map_err(|e| format!("Lỗi ghi DWORD {}\\{} [{}]: {}", hive, subkey, value_name, e))?;

    log_entry(
        "INFO",
        &format!("Đã ghi DWORD: {}\\{} -> {} = {}", hive, subkey, value_name, value),
    );

    Ok(())
}

/// Ghi giá trị chuỗi (SZ) vào Registry
pub fn set_registry_sz(
    hive: &str,
    subkey: &str,
    value_name: &str,
    value: &str,
    dry_run: bool,
) -> Result<(), String> {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!(
                "[Dry-Run] Ghi String {}\\{} -> {} = \"{}\"",
                hive, subkey, value_name, value
            ),
        );
        return Ok(());
    }

    let predef = get_predef_key(hive)
        .ok_or_else(|| format!("Hive không hợp lệ: {}", hive))?;

    let (key, _) = predef
        .create_subkey_with_flags(subkey, KEY_WRITE)
        .map_err(|e| format!("Lỗi mở/tạo subkey {}\\{}: {}", hive, subkey, e))?;

    key.set_value(value_name, &value)
        .map_err(|e| format!("Lỗi ghi SZ {}\\{} [{}]: {}", hive, subkey, value_name, e))?;

    log_entry(
        "INFO",
        &format!("Đã ghi String: {}\\{} -> {} = \"{}\"", hive, subkey, value_name, value),
    );

    Ok(())
}

/// Xóa một giá trị Registry khi rollback
pub fn delete_registry_value(
    hive: &str,
    subkey: &str,
    value_name: &str,
    dry_run: bool,
) -> Result<(), String> {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!("[Dry-Run] Xóa giá trị {}\\{} -> {}", hive, subkey, value_name),
        );
        return Ok(());
    }

    let predef = get_predef_key(hive)
        .ok_or_else(|| format!("Hive không hợp lệ: {}", hive))?;

    if let Ok(key) = predef.open_subkey_with_flags(subkey, KEY_WRITE) {
        let _ = key.delete_value(value_name);
        log_entry(
            "INFO",
            &format!("Đã hoàn tác (xóa) giá trị Registry: {}\\{} -> {}", hive, subkey, value_name),
        );
    }

    Ok(())
}

/// Khôi phục giá trị cũ từ bản sao lưu
pub fn restore_registry_entry(
    hive: &str,
    subkey: &str,
    value_name: &str,
    value_type: &str,
    original_data: Option<&str>,
    key_existed: bool,
    dry_run: bool,
) -> Result<(), String> {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!(
                "[Dry-Run] Khôi phục {}\\{} -> {} = {:?}",
                hive, subkey, value_name, original_data
            ),
        );
        return Ok(());
    }

    match original_data {
        Some(data) => {
            if value_type == "DWORD" {
                if let Ok(dw) = data.parse::<u32>() {
                    set_registry_dword(hive, subkey, value_name, dw, false)?;
                }
            } else {
                set_registry_sz(hive, subkey, value_name, data, false)?;
            }
        }
        None => {
            // Giá trị ban đầu không tồn tại -> Xóa giá trị đã thêm
            delete_registry_value(hive, subkey, value_name, false)?;
            // Nếu ban đầu key này cũng chưa hề tồn tại, ta có thể để nguyên hoặc xóa subkey rỗng
            let _ = key_existed;
        }
    }

    Ok(())
}

/// Kiểm tra xem subkey Registry có tồn tại hay không
pub fn registry_key_exists(hive: &str, subkey: &str) -> bool {
    let Some(predef) = get_predef_key(hive) else {
        return false;
    };
    predef.open_subkey_with_flags(subkey, KEY_READ).is_ok()
}

/// Xóa giá trị Registry nếu tồn tại, trả về `Ok(true)` nếu đã xóa, `Ok(false)` nếu không tồn tại.
pub fn delete_registry_value_if_exists(
    hive: &str,
    subkey: &str,
    value_name: &str,
) -> Result<bool, String> {
    let predef =
        get_predef_key(hive).ok_or_else(|| format!("Hive không hợp lệ: {}", hive))?;

    let key = match predef.open_subkey_with_flags(subkey, KEY_WRITE) {
        Ok(k) => k,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => {
            return Err(format!(
                "Lỗi mở khóa Registry {}\\{} để xóa giá trị {}: {}",
                hive, subkey, value_name, e
            ));
        }
    };

    match key.delete_value(value_name) {
        Ok(()) => {
            log_entry(
                "INFO",
                &format!(
                    "Đã xóa giá trị Registry: {}\\{} -> {}",
                    hive, subkey, value_name
                ),
            );
            Ok(true)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!(
            "Lỗi xóa giá trị Registry {}\\{} -> {}: {}",
            hive, subkey, value_name, e
        )),
    }
}
