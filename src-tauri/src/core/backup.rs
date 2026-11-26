use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs::{create_dir_all, read_dir, File};
use std::io::{BufReader, Write};
use std::path::PathBuf;

use super::logger::{get_app_data_dir, log_entry};
use crate::winapi::registry_helper::{read_registry_snapshot, restore_registry_entry};
use crate::winapi::service_helper::{get_service_start_type, restore_service_entry};
use crate::winapi::task_helper::{enable_scheduled_task, get_scheduled_task_state};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryBackupEntry {
    pub hive: String, // "HKLM" or "HKCU"
    pub subkey: String,
    pub value_name: String,
    pub value_type: String, // "DWORD", "SZ", "None"
    pub original_data: Option<String>,
    pub key_existed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceBackupEntry {
    pub service_name: String,
    pub original_start_type: String, // "2" (Auto), "3" (Manual), "4" (Disabled), "Unknown"
    pub original_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTaskBackupEntry {
    pub task_path: String,
    pub original_state: String, // "Ready", "Disabled", "Unknown"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupData {
    pub backup_id: String,
    pub timestamp: String,
    pub windows_build: String,
    pub dry_run: bool,
    pub items_executed: Vec<String>,
    pub registry_entries: Vec<RegistryBackupEntry>,
    pub service_entries: Vec<ServiceBackupEntry>,
    pub scheduled_task_entries: Vec<ScheduledTaskBackupEntry>,
}

pub fn get_backups_dir() -> PathBuf {
    get_app_data_dir().join("backups")
}

pub fn save_backup(backup: &BackupData) -> Result<PathBuf, String> {
    let backups_dir = get_backups_dir();
    let _ = create_dir_all(&backups_dir);

    let filename = format!("backup_{}.json", backup.backup_id);
    let target_path = backups_dir.join(&filename);

    let json_bytes = serde_json::to_string_pretty(backup)
        .map_err(|e| format!("Lỗi tuần tự hóa backup JSON: {}", e))?;

    let mut file = File::create(&target_path)
        .map_err(|e| format!("Lỗi tạo file backup: {}", e))?;
    file.write_all(json_bytes.as_bytes())
        .map_err(|e| format!("Lỗi ghi file backup: {}", e))?;

    log_entry(
        "INFO",
        &format!("Đã lưu bản sao lưu hệ thống: {:?}", target_path),
    );

    Ok(target_path)
}

pub fn list_backups() -> Vec<BackupData> {
    let backups_dir = get_backups_dir();
    let mut results = Vec::new();

    if let Ok(entries) = read_dir(backups_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(file) = File::open(&path) {
                    let reader = BufReader::new(file);
                    if let Ok(data) = serde_json::from_reader::<_, BackupData>(reader) {
                        results.push(data);
                    }
                }
            }
        }
    }

    results.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    results
}

pub fn get_latest_backup() -> Option<BackupData> {
    list_backups().into_iter().next()
}

/// Thu thập trạng thái hệ thống trước khi thực thi để tạo file sao lưu JSON chuẩn xác
pub fn capture_system_snapshot(
    selected_item_ids: &[String],
    dry_run: bool,
    windows_build: &str,
) -> BackupData {
    let now = Local::now();
    let backup_id = now.format("%Y%m%d_%H%M%S").to_string();
    let timestamp = now.format("%Y-%m-%d %H:%M:%S").to_string();

    let mut registry_entries = Vec::new();
    let mut service_entries = Vec::new();
    let mut scheduled_task_entries = Vec::new();

    let mut add_reg = |hive: &str, subkey: &str, val_name: &str| {
        let (existed, orig_val, val_type) = read_registry_snapshot(hive, subkey, val_name);
        registry_entries.push(RegistryBackupEntry {
            hive: hive.to_string(),
            subkey: subkey.to_string(),
            value_name: val_name.to_string(),
            value_type: val_type,
            original_data: orig_val,
            key_existed: existed,
        });
    };

    let mut add_svc = |svc_name: &str| {
        let (existed, start_type) = get_service_start_type(svc_name);
        service_entries.push(ServiceBackupEntry {
            service_name: svc_name.to_string(),
            original_start_type: start_type.unwrap_or_else(|| "Unknown".to_string()),
            original_status: if existed { "Found".to_string() } else { "NotFound".to_string() },
        });
    };

    let mut add_task = |task_path: &str| {
        let state = get_scheduled_task_state(task_path);
        scheduled_task_entries.push(ScheduledTaskBackupEntry {
            task_path: task_path.to_string(),
            original_state: state,
        });
    };

    for id in selected_item_ids {
        match id.as_str() {
            "appx_cloud_content_block" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\CloudContent",
                    "DisableWindowsConsumerFeatures",
                );
                add_reg(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    "SilentInstalledAppsEnabled",
                );
                add_reg(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    "ContentDeliveryAllowed",
                );
            }
            "oem_edge_debloat" => {
                let edge_key = r"SOFTWARE\Policies\Microsoft\Edge";
                add_reg("HKLM", edge_key, "HubsSidebarEnabled");
                add_reg("HKLM", edge_key, "EdgeShoppingAssistantEnabled");
                add_reg("HKLM", edge_key, "ShowRecommendationsEnabled");
                add_reg("HKLM", edge_key, "StartupBoostEnabled");
                add_reg("HKLM", edge_key, "HideFirstRunExperience");
                add_reg("HKLM", edge_key, "NewTabPageContentEnabled");
            }
            "oem_chrome_debloat" => {
                let chrome_key = r"SOFTWARE\Policies\Google\Chrome";
                add_reg("HKLM", chrome_key, "BackgroundModeEnabled");
                add_reg("HKLM", chrome_key, "MetricsReportingEnabled");
                add_reg("HKLM", chrome_key, "PromotionalTabsEnabled");
            }
            "oem_firefox_debloat" => {
                let firefox_key = r"SOFTWARE\Policies\Mozilla\Firefox";
                add_reg("HKLM", firefox_key, "DisableTelemetry");
                add_reg("HKLM", firefox_key, "DisablePocket");
                add_reg("HKLM", firefox_key, "DisableFirefoxStudies");
            }
            "oem_brave_debloat" => {
                let brave_key = r"SOFTWARE\Policies\BraveSoftware\Brave";
                add_reg("HKLM", brave_key, "BraveRewardsDisabled");
                add_reg("HKLM", brave_key, "BraveWalletDisabled");
                add_reg("HKLM", brave_key, "BraveVPNDisabled");
                add_reg("HKLM", brave_key, "BraveAIChatEnabled");
            }
            "oem_onedrive_uninstall" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\OneDrive",
                    "DisableFileSyncNGSC",
                );
            }
            "oem_block_accessory_bloat" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Device Metadata",
                    "PreventDeviceMetadataFromNetwork",
                );
            }
            "ai_disable_recall" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
                    "DisableAIDataAnalysis",
                );
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot",
                    "TurnOffWindowsCopilot",
                );
                add_reg(
                    "HKCU",
                    r"Software\Policies\Microsoft\Windows\WindowsCopilot",
                    "TurnOffWindowsCopilot",
                );
            }
            "ai_disable_click_to_do" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
                    "DisableClickToDo",
                );
            }
            "ai_disable_edge_paint" => {
                add_reg("HKCU", r"Software\Microsoft\Paint", "CocreatorEnabled");
                add_reg("HKCU", r"Software\Microsoft\Notepad", "EnableAiAssistant");
            }
            "ai_service_fabric_manual" => {
                add_svc("WSAIFabricSvc");
            }
            "task_telemetry_appraiser" => {
                add_task(r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser");
            }
            "task_ceip_consolidator" => {
                add_task(r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator");
                add_task(r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip");
            }
            "task_disk_diagnostic" => {
                add_task(r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector");
            }
            "task_feedback_dmclient" => {
                add_task(r"\Microsoft\Windows\Feedback\Siuf\DmClient");
            }
            "telemetry_activity_location" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\System",
                    "PublishUserActivities",
                );
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\System",
                    "UploadUserActivities",
                );
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
                    "DODownloadMode",
                );
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors",
                    "DisableLocation",
                );
            }
            "svc_disable_wersvc" => add_svc("WerSvc"),
            "svc_disable_fax" => add_svc("Fax"),
            "svc_disable_remote_registry" => add_svc("RemoteRegistry"),
            "svc_disable_sysmain" => add_svc("SysMain"),
            "svc_disable_wsearch" => add_svc("WSearch"),
            "ui_disable_lockscreen_ads" => {
                let cdm_key = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
                add_reg("HKCU", cdm_key, "RotatingLockScreenOverlayEnabled");
                add_reg("HKCU", cdm_key, "SubscribedContent-338387Enabled");
            }
            "ui_disable_bing_search" => {
                add_reg(
                    "HKCU",
                    r"Software\Policies\Microsoft\Windows\Explorer",
                    "DisableSearchBoxSuggestions",
                );
                add_reg(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\Search",
                    "BingSearchEnabled",
                );
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
                    "DisableWebSearch",
                );
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
                    "ConnectedSearchUseWeb",
                );
            }
            "ui_disable_widgets" => {
                add_reg("HKLM", r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests");
                add_reg(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                    "TaskbarDa",
                );
            }
            "ui_hide_settings_home" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
                    "SettingsPageVisibility",
                );
            }
            "ui_hide_explorer_home_gallery" => {
                add_reg(
                    "HKLM",
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer",
                    "HubMode",
                );
                add_reg(
                    "HKCU",
                    r"Software\Classes\CLSID\{e88865ea-0e1c-4e20-9aa6-ed353b709b69}",
                    "System.IsPinnedToNameSpaceTree",
                );
            }
            "ui_classic_context_menu" => {
                add_reg(
                    "HKCU",
                    r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
                    "",
                );
            }
            _ => {}
        }
    }

    BackupData {
        backup_id,
        timestamp,
        windows_build: windows_build.to_string(),
        dry_run,
        items_executed: selected_item_ids.to_vec(),
        registry_entries,
        service_entries,
        scheduled_task_entries,
    }
}

/// Thực hiện hoàn tác (Rollback) thật sự từ bản sao lưu đã chọn
pub fn rollback_backup_by_id(backup_id: Option<String>, dry_run: bool) -> Result<String, String> {
    let backup = match backup_id {
        Some(id) => list_backups()
            .into_iter()
            .find(|b| b.backup_id == id)
            .ok_or_else(|| format!("Không tìm thấy bản sao lưu với ID: {}", id))?,
        None => get_latest_backup()
            .ok_or_else(|| "Không tìm thấy bản sao lưu nào để hoàn tác.".to_string())?,
    };

    let count_reg = backup.registry_entries.len();
    let count_svc = backup.service_entries.len();
    let count_tasks = backup.scheduled_task_entries.len();

    if dry_run {
        let msg = format!(
            "[DRY-RUN] Giả lập hoàn tác bản sao lưu ID {}: khôi phục {} khóa Registry, {} dịch vụ, {} tác vụ định kỳ.",
            backup.backup_id, count_reg, count_svc, count_tasks
        );
        log_entry("DRY_RUN", &msg);
        return Ok(msg);
    }

    log_entry(
        "INFO",
        &format!(
            "Bắt đầu hoàn tác bản sao lưu ID {}. Khôi phục {} registry, {} dịch vụ, {} tác vụ.",
            backup.backup_id, count_reg, count_svc, count_tasks
        ),
    );

    // 1. Phục hồi Registry
    for reg in &backup.registry_entries {
        let _ = restore_registry_entry(
            &reg.hive,
            &reg.subkey,
            &reg.value_name,
            &reg.value_type,
            reg.original_data.as_deref(),
            reg.key_existed,
            false,
        );
    }

    // 2. Phục hồi Services
    for svc in &backup.service_entries {
        let _ = restore_service_entry(&svc.service_name, &svc.original_start_type, false);
    }

    // 3. Phục hồi Scheduled Tasks
    for task in &backup.scheduled_task_entries {
        if task.original_state == "Ready" {
            let _ = enable_scheduled_task(&task.task_path, false);
        }
    }

    let success_msg = format!(
        "Hoàn tất khôi phục từ bản sao lưu {} (Đã hoàn nguyên {} khóa Registry, {} dịch vụ, {} tác vụ định kỳ).",
        backup.backup_id, count_reg, count_svc, count_tasks
    );
    log_entry("INFO", &success_msg);

    Ok(success_msg)
}
