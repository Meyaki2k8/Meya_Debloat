use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::logger::{get_logs_dir, log_entry};
use crate::winapi::admin::is_process_elevated;
use crate::winapi::process_helper::{
    run_command_with_timeout, run_powershell_script, RESTORE_POINT_TIMEOUT,
};
use crate::winapi::registry_helper::{
    delete_registry_value, read_registry_snapshot, set_registry_dword,
};
use crate::winapi::service_helper::{get_service_start_type, set_service_start_type};

const ENABLE_RESTORE_TIMEOUT: Duration = Duration::from_secs(20);
const MANUAL_RP_TIMEOUT: Duration = Duration::from_secs(45);
const LIST_RP_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePointStatus {
    pub rstrui_exists: bool,
    pub policy_blocked: bool,
    pub policy_disable_sr: bool,
    pub policy_disable_config: bool,
    pub vss_start_type: Option<u32>,
    pub vss_disabled: bool,
    pub swprv_start_type: Option<u32>,
    pub swprv_disabled: bool,
    pub system_protection_enabled: bool,
    pub is_healthy: bool,
    pub summary_vi: String,
    pub summary_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixRestoreResult {
    pub success: bool,
    pub rstrui_missing: bool,
    pub status: RestorePointStatus,
    pub message_vi: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePointEntry {
    pub sequence_number: u32,
    pub description: String,
    pub creation_time: String,
    pub restore_point_type: String,
}

#[derive(Deserialize)]
struct RawRestorePoint {
    #[serde(rename = "SequenceNumber")]
    sequence_number: Option<u32>,
    #[serde(rename = "Description")]
    description: Option<String>,
    #[serde(rename = "CreationTime")]
    creation_time: Option<String>,
    #[serde(rename = "RestorePointType")]
    restore_point_type: Option<u32>,
}

fn get_rstrui_path() -> PathBuf {
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    PathBuf::from(sys_root).join("System32").join("rstrui.exe")
}

fn map_restore_point_type(code: Option<u32>) -> String {
    match code {
        Some(0) => "Cài đặt ứng dụng".to_string(),
        Some(1) => "Gỡ cài đặt".to_string(),
        Some(10) => "Cài Driver".to_string(),
        Some(12) => "Thay đổi cấu hình".to_string(),
        Some(13) => "Thao tác bị hủy".to_string(),
        _ => "Hệ thống".to_string(),
    }
}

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

    let safe_desc = description.replace('\'', "''");
    let script = format!(
        "Checkpoint-Computer -Description '{}' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop",
        safe_desc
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

/// Kiểm tra toàn diện trạng thái Windows Restore Point (bao gồm nhận diện Windows Custom)
pub fn check_restore_point_status_sync() -> RestorePointStatus {
    let rstrui_exists = get_rstrui_path().exists();

    let (_, disable_sr_val, _) = read_registry_snapshot(
        "HKLM",
        r"SOFTWARE\Policies\Microsoft\Windows NT\SystemRestore",
        "DisableSR",
    );
    let (_, disable_cfg_val, _) = read_registry_snapshot(
        "HKLM",
        r"SOFTWARE\Policies\Microsoft\Windows NT\SystemRestore",
        "DisableConfig",
    );

    let policy_disable_sr = disable_sr_val.as_deref() == Some("1");
    let policy_disable_config = disable_cfg_val.as_deref() == Some("1");
    let policy_blocked = policy_disable_sr || policy_disable_config;

    let (_, vss_val) = get_service_start_type("VSS");
    let vss_start_type = vss_val.and_then(|v| v.parse::<u32>().ok());
    let vss_disabled = vss_start_type == Some(4);

    let (_, swprv_val) = get_service_start_type("swprv");
    let swprv_start_type = swprv_val.and_then(|v| v.parse::<u32>().ok());
    let swprv_disabled = swprv_start_type == Some(4);

    // Kiểm tra System Protection trên ổ C: qua khóa cấu hình SystemRestore
    let (_, rp_interval_val, _) = read_registry_snapshot(
        "HKLM",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
        "RPSessionInterval",
    );
    let (_, disk_percent_val, _) = read_registry_snapshot(
        "HKLM",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore\cfg",
        "DiskPercent",
    );

    let rp_interval = rp_interval_val
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let has_cfg = disk_percent_val.is_some();
    let system_protection_enabled = rp_interval >= 1 && has_cfg && !policy_blocked;

    let is_healthy =
        rstrui_exists && !policy_blocked && !vss_disabled && !swprv_disabled && system_protection_enabled;

    let (summary_vi, summary_en) = if !rstrui_exists {
        (
            "Phát hiện tệp hệ thống rstrui.exe không tồn tại (bản Windows Custom có thể đã cắt bỏ tính năng Khôi phục).".to_string(),
            "System file rstrui.exe is missing (this Custom Windows build may have stripped System Restore).".to_string(),
        )
    } else if policy_blocked || vss_disabled || swprv_disabled || !system_protection_enabled {
        (
            "Tính năng Điểm khôi phục Windows hiện đang bị tắt hoặc bị chặn bởi chính sách/dịch vụ.".to_string(),
            "Windows System Restore is currently disabled or blocked by policy/services.".to_string(),
        )
    } else {
        (
            "Windows System Restore đang hoạt động bình thường và sẵn sàng bảo vệ ổ đĩa C:.".to_string(),
            "Windows System Restore is healthy and actively protecting drive C:.".to_string(),
        )
    };

    RestorePointStatus {
        rstrui_exists,
        policy_blocked,
        policy_disable_sr,
        policy_disable_config,
        vss_start_type,
        vss_disabled,
        swprv_start_type,
        swprv_disabled,
        system_protection_enabled,
        is_healthy,
        summary_vi,
        summary_en,
    }
}

/// Tự động sửa lỗi chính sách, dịch vụ VSS/swprv và bật System Protection cho ổ C:
pub fn fix_restore_point_issues_sync() -> Result<FixRestoreResult, String> {
    if !is_process_elevated() {
        return Err(
            "Cần chạy ứng dụng dưới quyền Quản trị viên (Administrator) để sửa lỗi và kích hoạt Khôi phục hệ thống."
                .to_string(),
        );
    }

    log_entry(
        "INFO",
        "Bắt đầu sửa lỗi cấu hình System Restore và dịch vụ VSS/swprv...",
    );

    // 1. Gỡ bỏ chính sách chặn System Restore (nếu có)
    let policy_subkey = r"SOFTWARE\Policies\Microsoft\Windows NT\SystemRestore";
    let _ = delete_registry_value("HKLM", policy_subkey, "DisableSR", false);
    let _ = delete_registry_value("HKLM", policy_subkey, "DisableConfig", false);

    // 2. Cho phép tạo nhiều điểm khôi phục liên tiếp trong 24h
    set_registry_dword(
        "HKLM",
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
        "SystemRestorePointCreationFrequency",
        0,
        false,
    )?;

    // 3. Đưa dịch vụ VSS và swprv về Manual (3) nếu đang bị Disabled (4), sau đó khởi chạy
    let (_, vss_val) = get_service_start_type("VSS");
    if vss_val.as_deref() == Some("4") {
        set_service_start_type("VSS", 3, false)?;
    }
    let _ = run_command_with_timeout("sc", &["start", "VSS"], Duration::from_secs(5));

    let (_, swprv_val) = get_service_start_type("swprv");
    if swprv_val.as_deref() == Some("4") {
        set_service_start_type("swprv", 3, false)?;
    }
    let _ = run_command_with_timeout("sc", &["start", "swprv"], Duration::from_secs(5));

    // 4. Kiểm tra tệp rstrui.exe
    let rstrui_exists = get_rstrui_path().exists();
    if !rstrui_exists {
        let status = check_restore_point_status_sync();
        log_entry(
            "WARN",
            "Không tìm thấy rstrui.exe khi sửa lỗi System Restore (Windows Custom).",
        );
        return Ok(FixRestoreResult {
            success: false,
            rstrui_missing: true,
            status,
            message_vi: "Đã mở khóa chính sách Registry và dịch vụ VSS/swprv, nhưng bản Windows Custom trên máy đã cắt bỏ tệp hệ thống rstrui.exe nên không thể bật System Restore gốc.".to_string(),
            message_en: "Unlocked Registry policies and VSS/swprv services, but this Custom Windows build removed %SystemRoot%\\System32\\rstrui.exe so native System Restore cannot be initialized.".to_string(),
        });
    }

    // 5. Kích hoạt System Protection trên ổ C: bằng PowerShell (CREATE_NO_WINDOW)
    let ps_out = run_powershell_script(
        "Enable-ComputerRestore -Drive 'C:\\' -ErrorAction Stop",
        ENABLE_RESTORE_TIMEOUT,
    )?;

    let status = check_restore_point_status_sync();

    if !ps_out.success && !status.is_healthy {
        let err_detail = ps_out.stderr.trim().to_string();
        log_entry(
            "WARN",
            &format!("Enable-ComputerRestore gặp lỗi: {}", err_detail),
        );
        return Err(format!(
            "Không thể bật System Protection cho ổ C: {}",
            if err_detail.is_empty() {
                "Lỗi không xác định từ Windows.".to_string()
            } else {
                err_detail
            }
        ));
    }

    log_entry(
        "INFO",
        "Đã sửa lỗi và kích hoạt Windows System Restore trên ổ C: thành công.",
    );

    Ok(FixRestoreResult {
        success: true,
        rstrui_missing: false,
        status,
        message_vi: "Đã mở khóa chính sách, khôi phục dịch vụ VSS/swprv và bật System Protection trên ổ C: thành công.".to_string(),
        message_en: "Policies unlocked, VSS/swprv services restored, and System Protection enabled on drive C:.".to_string(),
    })
}

/// Lấy danh sách các điểm khôi phục Windows hiện có trên máy
pub fn list_restore_points_sync() -> Result<Vec<RestorePointEntry>, String> {
    if !get_rstrui_path().exists() {
        return Ok(Vec::new());
    }

    let script = r#"Get-ComputerRestorePoint -ErrorAction SilentlyContinue | Select-Object SequenceNumber, Description, @{Name='CreationTime';Expression={$_.ConvertToDateTime($_.CreationTime).ToString('yyyy-MM-dd HH:mm:ss')}}, RestorePointType | ConvertTo-Json -Compress"#;

    let output = run_powershell_script(script, LIST_RP_TIMEOUT)?;
    if !output.success {
        return Ok(Vec::new());
    }

    let trimmed = output.stdout.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(Vec::new());
    }

    let raw_entries: Vec<RawRestorePoint> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if trimmed.starts_with('{') {
        serde_json::from_str::<RawRestorePoint>(trimmed)
            .map(|single| vec![single])
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut entries: Vec<RestorePointEntry> = raw_entries
        .into_iter()
        .filter_map(|raw| {
            let seq = raw.sequence_number?;
            Some(RestorePointEntry {
                sequence_number: seq,
                description: raw
                    .description
                    .unwrap_or_else(|| "Điểm khôi phục hệ thống".to_string()),
                creation_time: raw.creation_time.unwrap_or_default(),
                restore_point_type: map_restore_point_type(raw.restore_point_type),
            })
        })
        .collect();

    entries.sort_by(|a, b| b.sequence_number.cmp(&a.sequence_number));
    Ok(entries)
}

/// Tạo điểm khôi phục hệ thống thủ công theo mô tả người dùng nhập
pub fn create_restore_point_manual_sync(description: String) -> Result<String, String> {
    if !is_process_elevated() {
        return Err(
            "Cần chạy ứng dụng dưới quyền Quản trị viên (Administrator) để tạo điểm khôi phục hệ thống."
                .to_string(),
        );
    }

    if !get_rstrui_path().exists() {
        return Err(
            "Không tìm thấy rstrui.exe trên máy (bản Windows Custom đã cắt bỏ tính năng Khôi phục hệ thống)."
                .to_string(),
        );
    }

    let trimmed = description.trim();
    let final_desc = if trimmed.is_empty() {
        "Meya Debloat Manual Restore Point".to_string()
    } else {
        trimmed.to_string()
    };

    log_entry(
        "INFO",
        &format!("Người dùng tạo điểm khôi phục thủ công: '{}'", final_desc),
    );

    let safe_desc = final_desc.replace('\'', "''");
    let script = format!(
        "Checkpoint-Computer -Description '{}' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop",
        safe_desc
    );

    let out = run_powershell_script(&script, MANUAL_RP_TIMEOUT)?;
    if out.success {
        log_entry(
            "INFO",
            &format!("Tạo điểm khôi phục thủ công thành công: '{}'", final_desc),
        );
        Ok(format!(
            "Đã tạo thành công điểm khôi phục: '{}'",
            final_desc
        ))
    } else {
        let err = out.stderr.trim();
        log_entry(
            "WARN",
            &format!("Tạo điểm khôi phục thủ công thất bại: {}", err),
        );
        Err(format!(
            "Không thể tạo điểm khôi phục: {}",
            if err.is_empty() {
                "Hãy đảm bảo đã sửa lỗi và bật System Protection trên ổ C:."
            } else {
                err
            }
        ))
    }
}

/// Mở trình Khôi phục Hệ thống chuẩn của Windows (rstrui.exe)
pub fn open_system_restore_ui_sync() -> Result<(), String> {
    let rstrui_path = get_rstrui_path();
    if !rstrui_path.exists() {
        return Err(
            "Không tìm thấy tệp rstrui.exe (bản Windows Custom có thể đã cắt bỏ công cụ Khôi phục hệ thống)."
                .to_string(),
        );
    }

    Command::new(&rstrui_path)
        .spawn()
        .map_err(|e| format!("Không thể khởi chạy trình Khôi phục Windows: {}", e))?;

    log_entry("INFO", "Đã mở trình Khôi phục hệ thống Windows (rstrui.exe).");
    Ok(())
}

/// Mở thư mục chứa tệp nhật ký hoạt động cục bộ của Meya Debloat
pub fn open_logs_folder_sync() -> Result<(), String> {
    let logs_dir = get_logs_dir();
    let _ = std::fs::create_dir_all(&logs_dir);

    Command::new("explorer.exe")
        .arg(&logs_dir)
        .spawn()
        .map_err(|e| format!("Không thể mở thư mục nhật ký: {}", e))?;

    Ok(())
}
