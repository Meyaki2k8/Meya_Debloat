use super::logger::log_entry;
use crate::winapi::process_helper::{run_powershell_script, RESTORE_POINT_TIMEOUT};

/// Tạo điểm khôi phục hệ thống (Windows System Restore Point) trước khi thực thi
/// Chạy theo cơ chế lỗi mềm (soft-fail) và trả về bool để UI hiển thị trung thực.
pub fn create_system_restore_point(description: &str, dry_run: bool) -> bool {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!(
                "[Dry-Run] Mô phỏng tạo điểm khôi phục hệ thống: '{}'",
                description
            ),
        );
        return true;
    }

    log_entry(
        "INFO",
        &format!("Đang tạo điểm khôi phục hệ thống: '{}'...", description),
    );

    let script = format!(
        "Checkpoint-Computer -Description '{}' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop",
        description
    );

    match run_powershell_script(&script, RESTORE_POINT_TIMEOUT) {
        Ok(out) => {
            if out.success {
                log_entry(
                    "INFO",
                    &format!("Đã tạo thành công điểm khôi phục hệ thống: '{}'", description),
                );
                true
            } else {
                let err = out.stderr;
                log_entry(
                    "WARN",
                    &format!(
                        "Không thể tạo điểm khôi phục Windows (có thể System Protection đang bị tắt trên ổ C): {}",
                        err.trim()
                    ),
                );
                // Không ngắt tiến trình nếu máy tắt System Protection
                false
            }
        }
        Err(e) => {
            log_entry(
                "WARN",
                &format!("Lỗi gọi PowerShell tạo Restore Point: {}", e),
            );
            false
        }
    }
}
