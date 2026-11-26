use crate::core::logger::log_entry;
use super::registry_helper::{read_registry_snapshot, set_registry_dword};

/// Đọc loại khởi động (Start Type) của Windows Service qua Registry trực tiếp
/// 2 = Automatic, 3 = Manual, 4 = Disabled
pub fn get_service_start_type(service_name: &str) -> (bool, Option<String>) {
    let subkey = format!(r"SYSTEM\CurrentControlSet\Services\{}", service_name);
    let (existed, val, _) = read_registry_snapshot("HKLM", &subkey, "Start");
    (existed, val)
}

/// Chỉnh sửa Start Type của Windows Service an toàn và trực tiếp bằng Registry
pub fn set_service_start_type(
    service_name: &str,
    start_type: u32,
    dry_run: bool,
) -> Result<(), String> {
    let type_str = match start_type {
        2 => "Automatic (Tự động)",
        3 => "Manual (Thủ công)",
        4 => "Disabled (Vô hiệu hóa)",
        _ => "Custom",
    };

    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!(
                "[Dry-Run] Thiết lập dịch vụ '{}' -> Start = {} ({})",
                service_name, start_type, type_str
            ),
        );
        return Ok(());
    }

    let subkey = format!(r"SYSTEM\CurrentControlSet\Services\{}", service_name);
    set_registry_dword("HKLM", &subkey, "Start", start_type, false)?;

    log_entry(
        "INFO",
        &format!(
            "Đã cấu hình dịch vụ '{}' thành công: Start = {} ({})",
            service_name, start_type, type_str
        ),
    );

    Ok(())
}

/// Khôi phục trạng thái Service từ bản sao lưu
pub fn restore_service_entry(
    service_name: &str,
    original_start_type: &str,
    dry_run: bool,
) -> Result<(), String> {
    if let Ok(dw) = original_start_type.parse::<u32>() {
        set_service_start_type(service_name, dw, dry_run)?;
    }
    Ok(())
}
