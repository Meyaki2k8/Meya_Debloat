use crate::core::logger::log_entry;
use super::process_helper::{run_schtasks, SCHTASKS_TIMEOUT};

/// Đọc trạng thái hiện tại của Scheduled Task ("Ready", "Disabled", "Running", "Unknown")
pub fn get_scheduled_task_state(task_path: &str) -> String {
    let output = run_schtasks(&["/query", "/tn", task_path, "/fo", "csv", "/nh"], SCHTASKS_TIMEOUT);

    if let Ok(out) = output {
        let text = out.stdout;
        // CSV format: "TaskName","Next Run Time","Status"
        let parts: Vec<&str> = text.split(',').collect();
        if parts.len() >= 3 {
            let status = parts[2].trim().trim_matches('"');
            if !status.is_empty() {
                return status.to_string();
            }
        }
    }

    "Unknown".to_string()
}

/// Vô hiệu hóa một Scheduled Task
pub fn disable_scheduled_task(task_path: &str, dry_run: bool) -> Result<(), String> {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!("[Dry-Run] Vô hiệu hóa Scheduled Task: {}", task_path),
        );
        return Ok(());
    }

    let output = run_schtasks(&["/change", "/tn", task_path, "/disable"], SCHTASKS_TIMEOUT)
        .map_err(|e| format!("Lỗi thực thi schtasks /disable cho {}: {}", task_path, e))?;

    if !output.success {
        let err_msg = output.stderr;
        log_entry(
            "WARN",
            &format!(
                "Không thể tắt task '{}' (có thể không tồn tại hoặc không đủ quyền): {}",
                task_path, err_msg.trim()
            ),
        );
    } else {
        log_entry("INFO", &format!("Đã tắt Scheduled Task: {}", task_path));
    }

    Ok(())
}

/// Bật lại Scheduled Task (khi Rollback)
pub fn enable_scheduled_task(task_path: &str, dry_run: bool) -> Result<(), String> {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!("[Dry-Run] Kích hoạt lại Scheduled Task: {}", task_path),
        );
        return Ok(());
    }

    let output = run_schtasks(&["/change", "/tn", task_path, "/enable"], SCHTASKS_TIMEOUT)
        .map_err(|e| format!("Lỗi thực thi schtasks /enable cho {}: {}", task_path, e))?;

    if !output.success {
        let err_msg = output.stderr;
        log_entry(
            "WARN",
            &format!(
                "Không thể kích hoạt lại task '{}': {}",
                task_path, err_msg.trim()
            ),
        );
    } else {
        log_entry("INFO", &format!("Đã kích hoạt lại Scheduled Task: {}", task_path));
    }

    Ok(())
}
