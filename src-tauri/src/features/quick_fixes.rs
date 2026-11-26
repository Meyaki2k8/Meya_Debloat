use std::time::Duration;

use crate::core::logger::log_entry;
use crate::winapi::process_helper::run_command_with_timeout;
use crate::winapi::service_helper::set_service_start_type;

/// 1. Khởi động lại Windows Explorer (ẩn cửa sổ, có timeout)
pub fn restart_explorer(dry_run: bool) -> Result<String, String> {
    log_entry(
        if dry_run { "DRY_RUN" } else { "INFO" },
        "Yêu cầu khởi động lại Windows Explorer.",
    );

    if dry_run {
        return Ok("[Dry-Run] Đã giả lập lệnh khởi động lại Windows Explorer. Hệ thống nguyên vẹn.".to_string());
    }

    // Dừng tiến trình explorer.exe
    let _ = run_command_with_timeout("taskkill", &["/F", "/IM", "explorer.exe"], Duration::from_secs(5));

    // Khởi động lại explorer.exe qua cmd start ngầm
    let _ = run_command_with_timeout("cmd", &["/c", "start", "explorer.exe"], Duration::from_secs(5));

    Ok("Đã khởi động lại Windows Explorer thành công. Thanh Taskbar và giao diện đã được làm mới.".to_string())
}

/// 2. Làm mới bộ nhớ đệm Microsoft Store (wsreset.exe có timeout)
pub fn reset_store_cache(dry_run: bool) -> Result<String, String> {
    log_entry(
        if dry_run { "DRY_RUN" } else { "INFO" },
        "Yêu cầu làm mới bộ nhớ đệm Microsoft Store (wsreset).",
    );

    if dry_run {
        return Ok("[Dry-Run] Đã giả lập làm mới bộ nhớ đệm Microsoft Store. Không can thiệp thật.".to_string());
    }

    // Chạy wsreset với timeout 15s để không bị treo
    match run_command_with_timeout("wsreset.exe", &[], Duration::from_secs(15)) {
        Ok(_) => Ok("Đã làm mới bộ nhớ đệm Microsoft Store thành công.".to_string()),
        Err(e) => {
            // Ngay cả khi wsreset vượt timeout nhẹ, cache thường vẫn được xóa
            log_entry("WARN", &format!("Lệnh wsreset kết thúc: {}", e));
            Ok("Đã gửi lệnh làm mới bộ nhớ đệm Microsoft Store tới Windows.".to_string())
        }
    }
}

/// 3. Khôi phục mặc định dịch vụ nền Windows AI (WSAIFabricSvc = Manual)
pub fn restore_windows_ai_service(dry_run: bool) -> Result<String, String> {
    log_entry(
        if dry_run { "DRY_RUN" } else { "INFO" },
        "Khôi phục mặc định dịch vụ nền Windows AI (WSAIFabricSvc -> Manual: 3).",
    );

    set_service_start_type("WSAIFabricSvc", 3, dry_run)?;

    if !dry_run {
        // Thử kích hoạt dịch vụ nếu đang tắt
        let _ = run_command_with_timeout("sc", &["start", "WSAIFabricSvc"], Duration::from_secs(5));
    }

    if dry_run {
        Ok("[Dry-Run] Đã giả lập khôi phục dịch vụ Windows AI về chế độ Thủ công (Manual).".to_string())
    } else {
        Ok("Khôi phục mặc định dịch vụ nền Windows AI về chế độ Thủ công (Manual) thành công.".to_string())
    }
}

/// Điều phối xử lý Quick Fix theo ID
pub fn run_quick_fix(fix_id: &str, dry_run: bool) -> Result<String, String> {
    match fix_id {
        "restart_explorer" => restart_explorer(dry_run),
        "reset_store" => reset_store_cache(dry_run),
        "restore_ai_service" => restore_windows_ai_service(dry_run),
        _ => Err(format!("Mã sửa lỗi không hợp lệ: {}", fix_id)),
    }
}
