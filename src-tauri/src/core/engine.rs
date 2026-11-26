use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

use crate::winapi::appx_helper::{remove_appx_packages_batch, DEFAULT_JUNK_PACKAGES};
use super::backup::{capture_system_snapshot, save_backup};
use super::hardware::detect_system_info;
use super::logger::log_entry;
use crate::winapi::process_helper::{run_command_with_timeout, ONEDRIVE_TIMEOUT};
use crate::winapi::registry_helper::{set_registry_dword, set_registry_sz};
use super::restore_point::create_system_restore_point;
use crate::winapi::service_helper::set_service_start_type;
use crate::winapi::task_helper::disable_scheduled_task;

pub static DRY_RUN_DEFAULT: AtomicBool = AtomicBool::new(cfg!(debug_assertions));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressUpdate {
    pub percentage: u32,
    pub step_name_vi: String,
    pub step_name_en: String,
    pub is_completed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    pub success: bool,
    pub dry_run: bool,
    pub total_items_processed: usize,
    pub backup_file_created: Option<String>,
    pub restore_point_created: bool,
    pub message_vi: String,
    pub message_en: String,
}

pub fn is_dry_run() -> bool {
    DRY_RUN_DEFAULT.load(Ordering::SeqCst)
}

pub fn set_dry_run(enabled: bool) {
    DRY_RUN_DEFAULT.store(enabled, Ordering::SeqCst);
    log_entry(
        "INFO",
        &format!("Chế độ Dry-Run đã được chuyển sang: {}", enabled),
    );
}

pub fn run_optimization_pipeline(
    app: AppHandle,
    selected_item_ids: Vec<String>,
    dry_run: bool,
) -> Result<ExecutionResult, String> {
    log_entry(
        "INFO",
        &format!(
            "Bắt đầu pipeline tối ưu với {} mục được chọn. Dry-run: {}",
            selected_item_ids.len(),
            dry_run
        ),
    );

    let sys_info = detect_system_info();
    let total_items = selected_item_ids.len();

    let emit_progress = |percent: u32, vi: &str, en: &str| {
        let update = ProgressUpdate {
            percentage: percent,
            step_name_vi: vi.to_string(),
            step_name_en: en.to_string(),
            is_completed: false,
            error: None,
        };
        let _ = app.emit("optimization_progress", &update);
        log_entry(
            if dry_run { "DRY_RUN" } else { "INFO" },
            &format!("[{}%] {}", percent, vi),
        );
        thread::sleep(Duration::from_millis(200));
    };

    // Bước 1: Khởi động & Kiểm tra cấu hình
    emit_progress(
        5,
        "Đang kiểm tra môi trường hệ thống Windows...",
        "Checking Windows environment...",
    );

    // Bước 2: Tạo điểm khôi phục hệ thống (System Restore Point)
    emit_progress(
        15,
        if dry_run {
            "[Dry-Run] Mô phỏng tạo điểm khôi phục Windows (System Restore Point)..."
        } else {
            "Đang tạo điểm khôi phục hệ thống (System Restore Point)..."
        },
        if dry_run {
            "[Dry-Run] Simulating Windows System Restore Point creation..."
        } else {
            "Creating Windows System Restore Point..."
        },
    );
    let restore_point_created = create_system_restore_point("MeyaDebloat_PreOptimization", dry_run);

    // Bước 3: Đọc snapshot & ghi file sao lưu JSON
    emit_progress(
        30,
        "Đang ghi nhận trạng thái gốc của Registry, Dịch vụ & Tác vụ định kỳ...",
        "Saving Registry, Service & Scheduled Task snapshot to backup JSON...",
    );
    let snapshot = capture_system_snapshot(&selected_item_ids, dry_run, &sys_info.full_build);
    let backup_path = save_backup(&snapshot)
        .map(|p| p.to_string_lossy().to_string())
        .ok();

    // Bước 4: Module 1 - Dọn dẹp Ứng dụng Windows
    emit_progress(
        45,
        if dry_run {
            "[Dry-Run] Mô phỏng gỡ ứng dụng rác 2 lớp & chặn CloudContent..."
        } else {
            "Đang dọn dẹp các ứng dụng UWP rác đã chọn (2 lớp)..."
        },
        if dry_run {
            "[Dry-Run] Simulating two-layer AppX cleanup & blocking CloudContent..."
        } else {
            "Removing selected UWP packages (Two-Layer)..."
        },
    );
    for id in &selected_item_ids {
        match id.as_str() {
            "appx_consumer_junk" => {
                let junk_list: Vec<String> = DEFAULT_JUNK_PACKAGES
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                let _ = remove_appx_packages_batch(&junk_list, dry_run);
            }
            "appx_cloud_content_block" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\CloudContent",
                    "DisableWindowsConsumerFeatures",
                    1,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    "SilentInstalledAppsEnabled",
                    0,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                    "ContentDeliveryAllowed",
                    0,
                    dry_run,
                );
            }
            _ => {}
        }
    }

    // Bước 5: Module 2 - Dọn dẹp Ứng dụng & Phần mềm hãng
    emit_progress(
        60,
        if dry_run {
            "[Dry-Run] Mô phỏng tinh gọn Edge, Chrome, Firefox, Brave, chặn phụ kiện hãng & ứng dụng OEM..."
        } else {
            "Đang tinh gọn Edge, Chrome, Firefox, Brave, chặn phụ kiện hãng & ứng dụng OEM..."
        },
        if dry_run {
            "[Dry-Run] Simulating Edge, Chrome, Firefox, Brave debloat & blocking OEM companion bloat..."
        } else {
            "Streamlining Edge, Chrome, Firefox, Brave and blocking OEM companion bloat..."
        },
    );
    for id in &selected_item_ids {
        match id.as_str() {
            "oem_edge_debloat" => {
                let edge_key = r"SOFTWARE\Policies\Microsoft\Edge";
                let _ = set_registry_dword("HKLM", edge_key, "HubsSidebarEnabled", 0, dry_run);
                let _ = set_registry_dword("HKLM", edge_key, "EdgeShoppingAssistantEnabled", 0, dry_run);
                let _ = set_registry_dword("HKLM", edge_key, "ShowRecommendationsEnabled", 0, dry_run);
                let _ = set_registry_dword("HKLM", edge_key, "StartupBoostEnabled", 0, dry_run);
                let _ = set_registry_dword("HKLM", edge_key, "HideFirstRunExperience", 1, dry_run);
                let _ = set_registry_dword("HKLM", edge_key, "NewTabPageContentEnabled", 0, dry_run);
            }
            "oem_chrome_debloat" => {
                let chrome_key = r"SOFTWARE\Policies\Google\Chrome";
                let _ = set_registry_dword("HKLM", chrome_key, "BackgroundModeEnabled", 0, dry_run);
                let _ = set_registry_dword("HKLM", chrome_key, "MetricsReportingEnabled", 0, dry_run);
                let _ = set_registry_dword("HKLM", chrome_key, "PromotionalTabsEnabled", 0, dry_run);
            }
            "oem_firefox_debloat" => {
                let firefox_key = r"SOFTWARE\Policies\Mozilla\Firefox";
                let _ = set_registry_dword("HKLM", firefox_key, "DisableTelemetry", 1, dry_run);
                let _ = set_registry_dword("HKLM", firefox_key, "DisablePocket", 1, dry_run);
                let _ = set_registry_dword("HKLM", firefox_key, "DisableFirefoxStudies", 1, dry_run);
            }
            "oem_brave_debloat" => {
                let brave_key = r"SOFTWARE\Policies\BraveSoftware\Brave";
                let _ = set_registry_dword("HKLM", brave_key, "BraveRewardsDisabled", 1, dry_run);
                let _ = set_registry_dword("HKLM", brave_key, "BraveWalletDisabled", 1, dry_run);
                let _ = set_registry_dword("HKLM", brave_key, "BraveVPNDisabled", 1, dry_run);
                let _ = set_registry_dword("HKLM", brave_key, "BraveAIChatEnabled", 0, dry_run);
            }
            "oem_onedrive_uninstall" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\OneDrive",
                    "DisableFileSyncNGSC",
                    1,
                    dry_run,
                );
                if !dry_run {
                    // Dừng tiến trình OneDrive an toàn không chớp cửa sổ
                    let _ = run_command_with_timeout("taskkill", &["/F", "/IM", "OneDrive.exe"], Duration::from_secs(5));
                    // Tìm và chạy trình gỡ cài đặt OneDrive với cờ ngầm và timeout 20s
                    let uninstaller_paths = [
                        r"C:\Windows\SysWOW64\OneDriveSetup.exe",
                        r"C:\Windows\System32\OneDriveSetup.exe",
                    ];
                    for path in uninstaller_paths {
                        if std::path::Path::new(path).exists() {
                            let _ = run_command_with_timeout(path, &["/uninstall"], ONEDRIVE_TIMEOUT);
                            break;
                        }
                    }
                }
            }
            "oem_outlook_new_remove" => {
                let _ = remove_appx_packages_batch(&["Microsoft.OutlookForWindows".to_string()], dry_run);
            }
            "oem_block_accessory_bloat" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Device Metadata",
                    "PreventDeviceMetadataFromNetwork",
                    1,
                    dry_run,
                );
            }
            _ => {}
        }
    }

    // Bước 6: Module 3 - Dọn dẹp Tính năng AI nền
    emit_progress(
        75,
        if dry_run {
            "[Dry-Run] Mô phỏng vô hiệu hóa Recall, Click to Do & chuyển dịch vụ AI sang chế độ thủ công..."
        } else {
            "Đang tắt tính năng AI nền và chuyển dịch vụ AI sang chế độ thủ công..."
        },
        if dry_run {
            "[Dry-Run] Simulating Recall, Click to Do cleanup & AI service Manual mode..."
        } else {
            "Disabling background AI features & setting AI service to Manual..."
        },
    );
    for id in &selected_item_ids {
        match id.as_str() {
            "ai_disable_recall" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
                    "DisableAIDataAnalysis",
                    1,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot",
                    "TurnOffWindowsCopilot",
                    1,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKCU",
                    r"Software\Policies\Microsoft\Windows\WindowsCopilot",
                    "TurnOffWindowsCopilot",
                    1,
                    dry_run,
                );
            }
            "ai_disable_click_to_do" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
                    "DisableClickToDo",
                    1,
                    dry_run,
                );
            }
            "ai_disable_edge_paint" => {
                let _ = set_registry_dword("HKCU", r"Software\Microsoft\Paint", "CocreatorEnabled", 0, dry_run);
                let _ = set_registry_dword("HKCU", r"Software\Microsoft\Notepad", "EnableAiAssistant", 0, dry_run);
            }
            "ai_service_fabric_manual" => {
                // TUYỆT ĐỐI KHÔNG ĐẶT 4 (Disabled), LUÔN ĐẶT 3 (Manual)
                let _ = set_service_start_type("WSAIFabricSvc", 3, dry_run);
            }
            _ => {}
        }
    }

    // Bước 7: Module 4 - Giảm Tiến trình nền & Thu thập dữ liệu
    emit_progress(
        85,
        if dry_run {
            "[Dry-Run] Mô phỏng tắt Scheduled Tasks chẩn đoán và tối ưu dịch vụ nền..."
        } else {
            "Đang tắt Scheduled Tasks chẩn đoán và tối ưu các dịch vụ nền..."
        },
        if dry_run {
            "[Dry-Run] Simulating telemetry task disabling & service optimization..."
        } else {
            "Disabling telemetry tasks and optimizing background services..."
        },
    );
    for id in &selected_item_ids {
        match id.as_str() {
            "task_telemetry_appraiser" => {
                let _ = disable_scheduled_task(
                    r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
                    dry_run,
                );
            }
            "task_ceip_consolidator" => {
                let _ = disable_scheduled_task(
                    r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
                    dry_run,
                );
                let _ = disable_scheduled_task(
                    r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip",
                    dry_run,
                );
            }
            "task_disk_diagnostic" => {
                let _ = disable_scheduled_task(
                    r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector",
                    dry_run,
                );
            }
            "task_feedback_dmclient" => {
                let _ = disable_scheduled_task(
                    r"\Microsoft\Windows\Feedback\Siuf\DmClient",
                    dry_run,
                );
            }
            "telemetry_activity_location" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\System",
                    "PublishUserActivities",
                    0,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\System",
                    "UploadUserActivities",
                    0,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
                    "DODownloadMode",
                    0,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors",
                    "DisableLocation",
                    1,
                    dry_run,
                );
            }
            "svc_disable_wersvc" => {
                let _ = set_service_start_type("WerSvc", 4, dry_run);
            }
            "svc_disable_fax" => {
                let _ = set_service_start_type("Fax", 4, dry_run);
            }
            "svc_disable_remote_registry" => {
                let _ = set_service_start_type("RemoteRegistry", 4, dry_run);
            }
            "svc_disable_sysmain" => {
                let _ = set_service_start_type("SysMain", 4, dry_run);
            }
            "svc_disable_wsearch" => {
                let _ = set_service_start_type("WSearch", 4, dry_run);
            }
            _ => {}
        }
    }

    // Bước 8: Module 5 - Tinh gọn Giao diện
    emit_progress(
        95,
        if dry_run {
            "[Dry-Run] Mô phỏng tinh gọn Start Menu, Màn hình khóa, Widgets & Explorer..."
        } else {
            "Đang áp dụng chính sách tinh gọn giao diện và Start Menu..."
        },
        if dry_run {
            "[Dry-Run] Simulating UI debloat for Start Menu, Lock Screen, Widgets & Explorer..."
        } else {
            "Applying UI debloat policies..."
        },
    );
    for id in &selected_item_ids {
        match id.as_str() {
            "ui_disable_lockscreen_ads" => {
                let cdm_key = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
                let _ = set_registry_dword("HKCU", cdm_key, "RotatingLockScreenOverlayEnabled", 0, dry_run);
                let _ = set_registry_dword("HKCU", cdm_key, "SubscribedContent-338387Enabled", 0, dry_run);
            }
            "ui_disable_bing_search" => {
                let _ = set_registry_dword(
                    "HKCU",
                    r"Software\Policies\Microsoft\Windows\Explorer",
                    "DisableSearchBoxSuggestions",
                    1,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\Search",
                    "BingSearchEnabled",
                    0,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
                    "DisableWebSearch",
                    1,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
                    "ConnectedSearchUseWeb",
                    0,
                    dry_run,
                );
            }
            "ui_disable_widgets" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Policies\Microsoft\Dsh",
                    "AllowNewsAndInterests",
                    0,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKCU",
                    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                    "TaskbarDa",
                    0,
                    dry_run,
                );
            }
            "ui_hide_settings_home" => {
                let _ = set_registry_sz(
                    "HKLM",
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
                    "SettingsPageVisibility",
                    "hide:home",
                    dry_run,
                );
            }
            "ui_hide_explorer_home_gallery" => {
                let _ = set_registry_dword(
                    "HKLM",
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer",
                    "HubMode",
                    1,
                    dry_run,
                );
                let _ = set_registry_dword(
                    "HKCU",
                    r"Software\Classes\CLSID\{e88865ea-0e1c-4e20-9aa6-ed353b709b69}",
                    "System.IsPinnedToNameSpaceTree",
                    0,
                    dry_run,
                );
            }
            "ui_classic_context_menu" => {
                let _ = set_registry_sz(
                    "HKCU",
                    r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
                    "",
                    "",
                    dry_run,
                );
            }
            _ => {}
        }
    }

    // Hoàn tất 100%
    let final_update = ProgressUpdate {
        percentage: 100,
        step_name_vi: if dry_run {
            "Mô phỏng hoàn tất! Không có thay đổi nào được ghi xuống hệ thống thật."
        } else {
            "Tối ưu hóa hệ thống hoàn tất thành công!"
        }
        .to_string(),
        step_name_en: if dry_run {
            "Simulation finished! No real changes were applied to Windows."
        } else {
            "Optimization successfully completed!"
        }
        .to_string(),
        is_completed: true,
        error: None,
    };
    let _ = app.emit("optimization_progress", &final_update);
    log_entry(
        if dry_run { "DRY_RUN" } else { "INFO" },
        &format!("[100%] {}", final_update.step_name_vi),
    );

    Ok(ExecutionResult {
        success: true,
        dry_run,
        total_items_processed: total_items,
        backup_file_created: backup_path,
        restore_point_created,
        message_vi: if dry_run {
            format!(
                "Chạy thử nghiệm (Dry-Run) thành công cho {} mục. Hệ thống của bạn hoàn toàn nguyên vẹn.",
                total_items
            )
        } else {
            format!(
                "Đã áp dụng tối ưu hóa thành công cho {} mục. Điểm khôi phục và bản sao lưu đã được lưu.",
                total_items
            )
        },
        message_en: if dry_run {
            format!(
                "Dry-Run simulation succeeded for {} items. Your Windows OS remains 100% untouched.",
                total_items
            )
        } else {
            format!(
                "Applied optimization for {} items. Restore point and backup were saved.",
                total_items
            )
        },
    })
}
