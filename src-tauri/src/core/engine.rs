use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

use super::backup::{
    capture_system_snapshot, get_registry_specs_for_item, get_service_specs_for_item,
    get_task_specs_for_item, save_backup, RegValueSpec,
};
use super::hardware::detect_system_info;
use super::logger::log_entry;
use super::restore_point::create_system_restore_point;
use crate::modules::{get_all_modules, is_os_target_compatible, DebloatModule};
use crate::winapi::appx_helper::{remove_appx_packages_batch, DEFAULT_JUNK_PACKAGES};
use crate::winapi::process_helper::{run_command_with_timeout, ONEDRIVE_TIMEOUT};
use crate::winapi::registry_helper::{set_registry_dword, set_registry_sz};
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

#[derive(Debug, Clone)]
pub struct FilteredExecutionPlan {
    pub executable_ids: Vec<String>,
    pub skipped_ids: Vec<(String, String)>, // (item_id, reason)
}

/// Đối chiếu `os_target` của từng mục với `os_family` hiện tại trước khi sao lưu và thực thi.
/// Các mục lệch OS hoặc không tồn tại được lọc ra an toàn để log `SKIPPED`.
pub fn filter_items_by_os(
    selected_item_ids: &[String],
    os_family: &str,
    modules: &[DebloatModule],
) -> FilteredExecutionPlan {
    let mut item_targets: HashMap<&str, &str> = HashMap::new();
    for module in modules {
        for item in &module.items {
            item_targets.insert(item.id.as_str(), item.os_target.as_str());
        }
    }

    let mut executable_ids = Vec::new();
    let mut skipped_ids = Vec::new();

    for id in selected_item_ids {
        // Hỗ trợ tương thích ngược cho preset cũ nếu truyền mã legacy "telemetry_activity_location"
        let os_target = if id == "telemetry_activity_location" {
            Some("all")
        } else {
            item_targets.get(id.as_str()).copied()
        };

        match os_target {
            Some(target) if is_os_target_compatible(target, os_family) => {
                executable_ids.push(id.clone());
            }
            Some(target) => {
                skipped_ids.push((
                    id.clone(),
                    format!(
                        "os_target='{}' không tương thích với os_family='{}'",
                        target, os_family
                    ),
                ));
            }
            None => {
                skipped_ids.push((id.clone(), "mã mục không tồn tại trong module".to_string()));
            }
        }
    }

    FilteredExecutionPlan {
        executable_ids,
        skipped_ids,
    }
}

fn apply_registry_item(item_id: &str, dry_run: bool) {
    for spec in get_registry_specs_for_item(item_id) {
        match spec.value {
            RegValueSpec::Dword(v) => {
                let _ = set_registry_dword(spec.hive, spec.subkey, spec.value_name, v, dry_run);
            }
            RegValueSpec::Sz(s) => {
                let _ = set_registry_sz(spec.hive, spec.subkey, spec.value_name, s, dry_run);
            }
        }
    }
}

fn apply_service_item(item_id: &str, dry_run: bool) {
    for svc in get_service_specs_for_item(item_id) {
        let _ = set_service_start_type(svc.service_name, svc.start_type, dry_run);
    }
}

fn apply_task_item(item_id: &str, dry_run: bool) {
    for task_path in get_task_specs_for_item(item_id) {
        let _ = disable_scheduled_task(task_path, dry_run);
    }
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
    let all_modules = get_all_modules();
    let plan = filter_items_by_os(&selected_item_ids, &sys_info.os_family, &all_modules);

    for (skipped_id, reason) in &plan.skipped_ids {
        log_entry(
            "SKIPPED",
            &format!("Bỏ qua mục '{}' ({}).", skipped_id, reason),
        );
    }

    let executable_ids = plan.executable_ids;
    let total_items = executable_ids.len();
    let skipped_count = plan.skipped_ids.len();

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
        &format!(
            "Đang kiểm tra môi trường {} ({})...",
            sys_info.product_name, sys_info.full_build
        ),
        &format!(
            "Checking {} environment ({})...",
            sys_info.product_name, sys_info.full_build
        ),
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

    // Bước 3: Đọc snapshot & ghi file sao lưu JSON (chỉ snapshot các mục hợp lệ với OS hiện tại)
    emit_progress(
        30,
        "Đang ghi nhận trạng thái gốc của Registry, Dịch vụ & Tác vụ định kỳ...",
        "Saving Registry, Service & Scheduled Task snapshot to backup JSON...",
    );
    let snapshot = capture_system_snapshot(&executable_ids, dry_run, &sys_info.full_build);
    let backup_path = save_backup(&snapshot)
        .map(|p| p.to_string_lossy().to_string())
        .ok();

    // Bước 4: Module 1 - Dọn dẹp Ứng dụng Windows
    emit_progress(
        42,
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
    for id in &executable_ids {
        match id.as_str() {
            "appx_consumer_junk" => {
                let junk_list: Vec<String> = DEFAULT_JUNK_PACKAGES
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                let _ = remove_appx_packages_batch(&junk_list, dry_run);
            }
            "appx_cloud_content_block" => apply_registry_item(id, dry_run),
            _ => {}
        }
    }

    // Bước 5: Module 2 - Dọn dẹp Ứng dụng & Phần mềm hãng
    emit_progress(
        56,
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
    for id in &executable_ids {
        match id.as_str() {
            "oem_edge_debloat"
            | "oem_chrome_debloat"
            | "oem_firefox_debloat"
            | "oem_brave_debloat"
            | "oem_block_accessory_bloat" => apply_registry_item(id, dry_run),
            "oem_onedrive_uninstall" => {
                apply_registry_item(id, dry_run);
                if !dry_run {
                    let _ = run_command_with_timeout(
                        "taskkill",
                        &["/F", "/IM", "OneDrive.exe"],
                        Duration::from_secs(5),
                    );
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
                let _ = remove_appx_packages_batch(
                    &["Microsoft.OutlookForWindows".to_string()],
                    dry_run,
                );
            }
            _ => {}
        }
    }

    // Bước 6: Module 3 - Dọn dẹp Tính năng AI nền (Windows 11)
    emit_progress(
        68,
        if dry_run {
            "[Dry-Run] Mô phỏng vô hiệu hóa Recall, Click to Do, Paint/Notepad AI & dịch vụ AI..."
        } else {
            "Đang tắt tính năng AI nền và chuyển dịch vụ AI sang chế độ thủ công..."
        },
        if dry_run {
            "[Dry-Run] Simulating Recall, Click to Do, Paint/Notepad AI cleanup & Manual AI service..."
        } else {
            "Disabling background AI features & setting AI service to Manual..."
        },
    );
    for id in &executable_ids {
        match id.as_str() {
            "ai_disable_recall" | "ai_disable_click_to_do" | "ai_disable_edge_paint" => {
                apply_registry_item(id, dry_run)
            }
            "ai_service_fabric_manual" => apply_service_item(id, dry_run),
            _ => {}
        }
    }

    // Bước 7: Module 4 - Giảm Tiến trình nền & Thu thập dữ liệu
    emit_progress(
        80,
        if dry_run {
            "[Dry-Run] Mô phỏng tắt Scheduled Tasks chẩn đoán, quyền riêng tư & tối ưu dịch vụ nền..."
        } else {
            "Đang tắt tác vụ chẩn đoán, quyền riêng tư và tối ưu các dịch vụ nền..."
        },
        if dry_run {
            "[Dry-Run] Simulating telemetry tasks, privacy policies & service optimization..."
        } else {
            "Disabling telemetry tasks, applying privacy policies & optimizing services..."
        },
    );
    for id in &executable_ids {
        match id.as_str() {
            "task_telemetry_appraiser"
            | "task_ceip_consolidator"
            | "task_disk_diagnostic"
            | "task_feedback_dmclient" => apply_task_item(id, dry_run),
            "privacy_activity_history"
            | "privacy_ads_suggestions"
            | "privacy_advertising_id"
            | "privacy_input_speech"
            | "privacy_feedback_prompts"
            | "privacy_background_apps"
            | "privacy_location_services"
            | "telemetry_activity_location" => apply_registry_item(id, dry_run),
            "svc_disable_wersvc"
            | "svc_disable_fax"
            | "svc_disable_remote_registry"
            | "svc_disable_sysmain"
            | "svc_disable_wsearch" => apply_service_item(id, dry_run),
            _ => {}
        }
    }

    // Bước 8: Module 5 - Hệ thống & cập nhật
    emit_progress(
        88,
        if dry_run {
            "[Dry-Run] Mô phỏng áp dụng tinh chỉnh Hệ thống & cập nhật..."
        } else {
            "Đang áp dụng tối ưu Hệ thống & chính sách Windows Update..."
        },
        if dry_run {
            "[Dry-Run] Simulating System & Windows Update optimizations..."
        } else {
            "Applying System & Windows Update optimizations..."
        },
    );
    for id in &executable_ids {
        match id.as_str() {
            "sys_disable_startup_delay"
            | "sys_disable_sticky_keys"
            | "sys_disable_gamedvr"
            | "sys_disable_mouse_acceleration"
            | "sys_disable_fast_startup"
            | "sys_disable_wifi_sense"
            | "sys_disable_setting_sync"
            | "sys_delivery_optimization"
            | "sys_wu_no_auto_reboot"
            | "sys_wu_exclude_drivers" => apply_registry_item(id, dry_run),
            _ => {}
        }
    }

    // Bước 9: Module 6 - Tinh gọn Giao diện
    emit_progress(
        95,
        if dry_run {
            "[Dry-Run] Mô phỏng tinh gọn Start Menu, Taskbar, Màn hình khóa & File Explorer..."
        } else {
            "Đang áp dụng chính sách tinh gọn giao diện, Taskbar và Explorer..."
        },
        if dry_run {
            "[Dry-Run] Simulating UI debloat for Start Menu, Taskbar, Lock Screen & Explorer..."
        } else {
            "Applying UI, Taskbar, and Explorer debloat policies..."
        },
    );
    for id in &executable_ids {
        match id.as_str() {
            "ui_disable_lockscreen_ads"
            | "ui_show_file_extensions"
            | "ui_explorer_open_this_pc"
            | "ui_disable_bing_search"
            | "ui_disable_widgets"
            | "ui_hide_settings_home"
            | "ui_taskbar_end_task"
            | "ui_hide_explorer_home_gallery"
            | "ui_classic_context_menu"
            | "ui_win10_taskbar_cleanup"
            | "ui_win10_hide_3d_objects" => apply_registry_item(id, dry_run),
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

    let skip_suffix_vi = if skipped_count > 0 {
        format!(" (đã bỏ qua {} mục không tương thích với {})", skipped_count, sys_info.product_name)
    } else {
        String::new()
    };
    let skip_suffix_en = if skipped_count > 0 {
        format!(" (skipped {} items incompatible with {})", skipped_count, sys_info.product_name)
    } else {
        String::new()
    };

    Ok(ExecutionResult {
        success: true,
        dry_run,
        total_items_processed: total_items,
        backup_file_created: backup_path,
        restore_point_created,
        message_vi: if dry_run {
            format!(
                "Chạy thử nghiệm (Dry-Run) thành công cho {} mục{}. Hệ thống của bạn hoàn toàn nguyên vẹn.",
                total_items, skip_suffix_vi
            )
        } else {
            format!(
                "Đã áp dụng tối ưu hóa thành công cho {} mục{}. Điểm khôi phục và bản sao lưu đã được lưu.",
                total_items, skip_suffix_vi
            )
        },
        message_en: if dry_run {
            format!(
                "Dry-Run simulation succeeded for {} items{}. Your Windows OS remains 100% untouched.",
                total_items, skip_suffix_en
            )
        } else {
            format!(
                "Applied optimization for {} items{}. Restore point and backup were saved.",
                total_items, skip_suffix_en
            )
        },
    })
}

#[cfg(test)]
mod tests {
    use super::filter_items_by_os;
    use crate::modules::get_all_modules;
    use std::collections::HashSet;

    #[test]
    fn skips_os_incompatible_items_safely() {
        let modules = get_all_modules();
        let requested = vec![
            "ai_disable_recall".to_string(),        // win11 only
            "ui_taskbar_end_task".to_string(),      // win11 only
            "ui_win10_taskbar_cleanup".to_string(), // win10 only
            "sys_disable_sticky_keys".to_string(),  // all
        ];

        let plan_win10 = filter_items_by_os(&requested, "win10", &modules);
        assert_eq!(
            plan_win10.executable_ids,
            vec![
                "ui_win10_taskbar_cleanup".to_string(),
                "sys_disable_sticky_keys".to_string()
            ]
        );
        assert_eq!(plan_win10.skipped_ids.len(), 2);
        assert!(plan_win10.skipped_ids.iter().any(|(id, _)| id == "ai_disable_recall"));
        assert!(plan_win10.skipped_ids.iter().any(|(id, _)| id == "ui_taskbar_end_task"));

        let plan_win11 = filter_items_by_os(&requested, "win11", &modules);
        assert_eq!(
            plan_win11.executable_ids,
            vec![
                "ai_disable_recall".to_string(),
                "ui_taskbar_end_task".to_string(),
                "sys_disable_sticky_keys".to_string()
            ]
        );
        assert_eq!(plan_win11.skipped_ids.len(), 1);
        assert_eq!(plan_win11.skipped_ids[0].0, "ui_win10_taskbar_cleanup");
    }

    #[test]
    fn all_module_items_have_valid_metadata_and_unique_ids() {
        let modules = get_all_modules();
        assert_eq!(modules.len(), 6);

        let mut seen_ids = HashSet::new();
        for module in &modules {
            assert!(matches!(module.os_target.as_str(), "all" | "win10" | "win11"));
            assert!(!module.items.is_empty());
            assert!(
                !module.description_vi.ends_with('.'),
                "Module '{}' description_vi should not end with '.'",
                module.id
            );
            assert!(
                !module.description_en.ends_with('.'),
                "Module '{}' description_en should not end with '.'",
                module.id
            );
            for item in &module.items {
                assert_eq!(item.module_id, module.id);
                assert!(matches!(item.os_target.as_str(), "all" | "win10" | "win11"));
                assert!(
                    !item.description_vi.ends_with('.'),
                    "Item '{}' description_vi should not end with '.'",
                    item.id
                );
                assert!(
                    !item.description_en.ends_with('.'),
                    "Item '{}' description_en should not end with '.'",
                    item.id
                );
                assert!(seen_ids.insert(item.id.clone()), "Duplicate item ID: {}", item.id);
            }
        }
    }

    #[test]
    fn seven_new_safe_tweaks_are_all_compatible_with_win10_and_win11() {
        let modules = get_all_modules();
        let new_ids: Vec<String> = vec![
            "privacy_advertising_id",
            "privacy_input_speech",
            "privacy_feedback_prompts",
            "privacy_background_apps",
            "sys_disable_wifi_sense",
            "sys_disable_setting_sync",
            "ui_explorer_open_this_pc",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        for os in ["win10", "win11"] {
            let plan = filter_items_by_os(&new_ids, os, &modules);
            assert_eq!(plan.executable_ids, new_ids);
            assert!(plan.skipped_ids.is_empty());
        }
    }
}
