use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use super::backup::{
    capture_system_snapshot, get_registry_specs_for_item, get_service_specs_for_item,
    get_task_specs_for_item, save_backup, RegValueSpec,
};
use super::hardware::detect_system_info;
use super::logger::log_entry;
use crate::modules::{get_all_modules, is_os_target_compatible, DebloatModule};
use crate::winapi::appx_helper::{remove_appx_packages_batch, DEFAULT_JUNK_PACKAGES};
use crate::winapi::process_helper::{run_command_with_timeout, CREATE_NO_WINDOW, ONEDRIVE_TIMEOUT};
use crate::winapi::registry_helper::{set_registry_dword, set_registry_sz};
use crate::winapi::service_helper::set_service_start_type;
use crate::winapi::task_helper::disable_scheduled_task;

const EDGE_UNINSTALL_TIMEOUT: Duration = Duration::from_secs(60);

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

fn parse_edge_version(dir_name: &str) -> Option<Vec<u32>> {
    let parts: Vec<u32> = dir_name
        .split('.')
        .map(|part| part.parse::<u32>().ok())
        .collect::<Option<Vec<u32>>>()?;
    if parts.len() >= 2 {
        Some(parts)
    } else {
        None
    }
}

fn get_edge_program_files_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(val) = std::env::var_os(var) {
            let path = PathBuf::from(val);
            let normalized = path.to_string_lossy().to_ascii_lowercase();
            if !roots.iter().any(|existing: &PathBuf| {
                existing.to_string_lossy().to_ascii_lowercase() == normalized
            }) {
                roots.push(path);
            }
        }
    }
    roots
}

/// Tìm `setup.exe` chính thức chỉ trong `<ProgramFiles*>\Microsoft\Edge\Application\<version>\Installer\setup.exe`.
/// Tuyệt đối không chạm tới thư mục `EdgeWebView` hoặc `EdgeCore`.
fn find_edge_setup_in_roots(roots: &[PathBuf]) -> Option<PathBuf> {
    for root in roots {
        let app_dir = root.join("Microsoft").join("Edge").join("Application");
        if !app_dir.is_dir() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&app_dir) else {
            continue;
        };

        let mut candidates: Vec<(Vec<u32>, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let version_dir = entry.path();
            if !version_dir.is_dir() {
                continue;
            }
            let Some(name) = version_dir.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(version) = parse_edge_version(name) else {
                continue;
            };
            let setup_exe = version_dir.join("Installer").join("setup.exe");
            if setup_exe.is_file() {
                let is_browser_only = !setup_exe.components().any(|component| {
                    let part = component.as_os_str().to_string_lossy();
                    part.eq_ignore_ascii_case("EdgeWebView")
                        || part.eq_ignore_ascii_case("EdgeCore")
                });
                if is_browser_only {
                    candidates.push((version, setup_exe));
                }
            }
        }

        candidates.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((_, best_setup)) = candidates.into_iter().next() {
            return Some(best_setup);
        }
    }
    None
}

/// Gỡ bỏ trình duyệt Microsoft Edge bằng trình gỡ cài đặt chính thức (giữ nguyên WebView2 Runtime).
fn uninstall_edge_browser_safely(dry_run: bool) {
    let setup_path = find_edge_setup_in_roots(&get_edge_program_files_roots());

    if dry_run {
        match setup_path {
            Some(path) => log_entry(
                "DRY_RUN",
                &format!(
                    "[Dry-Run] Mô phỏng gỡ trình duyệt Microsoft Edge qua '{}' (giữ nguyên WebView2).",
                    path.display()
                ),
            ),
            None => log_entry(
                "DRY_RUN",
                "[Dry-Run] Không tìm thấy trình duyệt Microsoft Edge (đã gỡ hoặc chưa cài). Bỏ qua an toàn, giữ nguyên WebView2.",
            ),
        }
        return;
    }

    let Some(setup_path) = setup_path else {
        log_entry(
            "INFO",
            "Không tìm thấy bộ gỡ Microsoft Edge (trình duyệt đã được gỡ từ trước hoặc chưa cài đặt). Bỏ qua an toàn, giữ nguyên WebView2.",
        );
        return;
    };

    log_entry(
        "INFO",
        &format!(
            "Đang gỡ cài đặt trình duyệt Microsoft Edge qua '{}' (giữ nguyên WebView2)...",
            setup_path.display()
        ),
    );

    let mut cmd = Command::new(&setup_path);
    cmd.args([
        "--uninstall",
        "--msedge",
        "--system-level",
        "--verbose-logging",
        "--force-uninstall",
    ]);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::null());
    cmd.stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            log_entry(
                "WARN",
                &format!("Không thể khởi chạy trình gỡ cài đặt Microsoft Edge: {}", e),
            );
            return;
        }
    };

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() || status.code() == Some(19) {
                    log_entry(
                        "INFO",
                        "Đã hoàn tất gỡ trình duyệt Microsoft Edge (thành phần nền WebView2 vẫn được giữ nguyên).",
                    );
                } else {
                    log_entry(
                        "WARN",
                        &format!(
                            "Trình gỡ cài đặt Microsoft Edge kết thúc với mã trạng thái {:?}.",
                            status.code()
                        ),
                    );
                }
                break;
            }
            Ok(None) => {
                if start.elapsed() >= EDGE_UNINSTALL_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    log_entry(
                        "WARN",
                        "Quá trình gỡ Microsoft Edge vượt quá thời gian chờ (60s), đã dừng tiến trình an toàn.",
                    );
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                log_entry(
                    "WARN",
                    &format!("Lỗi khi theo dõi tiến trình gỡ Microsoft Edge: {}", e),
                );
                break;
            }
        }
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

    // Bước 2: Đọc snapshot & ghi file sao lưu JSON (chỉ snapshot các mục hợp lệ với OS hiện tại)
    emit_progress(
        25,
        "Đang tạo bản sao lưu cấu hình...",
        "Creating backup snapshot...",
    );
    let snapshot = capture_system_snapshot(&executable_ids, dry_run, &sys_info.full_build);
    let backup_path = save_backup(&snapshot)
        .map(|p| p.to_string_lossy().to_string())
        .ok();

    // Bước 4: Module 1 - Dọn dẹp Ứng dụng Windows
    emit_progress(
        42,
        if dry_run {
            "[Dry-Run] Mô phỏng gỡ ứng dụng cài sẵn & chặn ứng dụng tài trợ..."
        } else {
            "Đang gỡ bỏ các ứng dụng cài sẵn đã chọn..."
        },
        if dry_run {
            "[Dry-Run] Simulating pre-installed app cleanup & sponsored app blocking..."
        } else {
            "Removing selected pre-installed apps..."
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
            "[Dry-Run] Mô phỏng tinh gọn trình duyệt, chặn phần mềm hãng & gỡ ứng dụng tùy chọn..."
        } else {
            "Đang tinh gọn trình duyệt, chặn phần mềm hãng & xử lý ứng dụng tùy chọn..."
        },
        if dry_run {
            "[Dry-Run] Simulating browser streamlining, OEM bloat blocking & optional app removal..."
        } else {
            "Streamlining browsers, blocking OEM bloat & processing optional apps..."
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
            "oem_edge_uninstall" => {
                apply_registry_item(id, dry_run);
                uninstall_edge_browser_safely(dry_run);
            }
            _ => {}
        }
    }

    // Bước 6: Module 3 - Dọn dẹp Tính năng AI nền (Windows 11)
    emit_progress(
        68,
        if dry_run {
            "[Dry-Run] Mô phỏng tắt tính năng AI nền & tối ưu dịch vụ AI..."
        } else {
            "Đang tắt tính năng AI nền và tối ưu dịch vụ AI..."
        },
        if dry_run {
            "[Dry-Run] Simulating background AI cleanup & service optimization..."
        } else {
            "Disabling background AI features & optimizing AI service..."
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
            | "privacy_find_my_device"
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
            | "ui_hide_start_view_category"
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
            "Mô phỏng hoàn tất! Không có thay đổi nào được ghi xuống hệ thống thật"
        } else {
            "Tối ưu hóa hệ thống hoàn tất thành công!"
        }
        .to_string(),
        step_name_en: if dry_run {
            "Simulation finished! No real changes were applied to Windows"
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

    let (message_vi, message_en) =
        format_execution_messages(total_items, skipped_count, &sys_info.product_name, dry_run);

    Ok(ExecutionResult {
        success: true,
        dry_run,
        total_items_processed: total_items,
        backup_file_created: backup_path,
        message_vi,
        message_en,
    })
}

fn format_execution_messages(
    total_items: usize,
    skipped_count: usize,
    product_name: &str,
    dry_run: bool,
) -> (String, String) {
    let skip_suffix_vi = if skipped_count > 0 {
        format!(
            " (đã bỏ qua {} mục không tương thích với {})",
            skipped_count, product_name
        )
    } else {
        String::new()
    };
    let skip_suffix_en = if skipped_count > 0 {
        format!(
            " (skipped {} items incompatible with {})",
            skipped_count, product_name
        )
    } else {
        String::new()
    };

    let message_vi = if dry_run {
        format!(
            "Chạy thử nghiệm (Dry-Run) thành công cho {} mục{}. Hệ thống của bạn hoàn toàn nguyên vẹn",
            total_items, skip_suffix_vi
        )
    } else {
        format!(
            "Đã áp dụng tối ưu cho {} mục{} và lưu bản sao lưu cấu hình",
            total_items, skip_suffix_vi
        )
    };

    let message_en = if dry_run {
        format!(
            "Dry-Run simulation succeeded for {} items{}. Your Windows OS remains 100% untouched",
            total_items, skip_suffix_en
        )
    } else {
        format!(
            "Applied optimization for {} items{} and saved backup snapshot",
            total_items, skip_suffix_en
        )
    };

    (message_vi, message_en)
}

#[cfg(test)]
mod tests {
    use super::{filter_items_by_os, find_edge_setup_in_roots, format_execution_messages};
    use crate::modules::{get_all_modules, SafetyLevel};
    use std::collections::HashSet;
    use std::fs::{create_dir_all, remove_dir_all, write};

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

    #[test]
    fn copy_standardization_removes_internal_and_ai_artifacts() {
        let banned_terms = [
            "Win11Debloat",
            "WSAIFabricSvc",
            "ms-gamingoverlay",
            "SysMain",
            "(2 lớp)",
            "(Two-Layer)",
            "(tùy chọn)",
            "(Optional)",
            "(Manual)",
            "qua chính sách hệ thống",
        ];
        for module in get_all_modules() {
            for field in [
                &module.name_vi,
                &module.name_en,
                &module.description_vi,
                &module.description_en,
            ] {
                for term in banned_terms {
                    assert!(
                        !field.contains(term),
                        "Module '{}' contains banned term '{}' in '{}'",
                        module.id,
                        term,
                        field
                    );
                }
            }
            for item in module.items {
                for field in [
                    &item.name_vi,
                    &item.name_en,
                    &item.description_vi,
                    &item.description_en,
                ] {
                    for term in banned_terms {
                        assert!(
                            !field.contains(term),
                            "Item '{}' contains banned term '{}' in '{}'",
                            item.id,
                            term,
                            field
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn edge_uninstall_and_start_category_metadata_and_os_filtering() {
        let modules = get_all_modules();
        let all_items: Vec<_> = modules.iter().flat_map(|m| m.items.iter()).collect();

        let edge_item = all_items
            .iter()
            .find(|i| i.id == "oem_edge_uninstall")
            .expect("Missing oem_edge_uninstall");
        assert_eq!(edge_item.os_target, "all");
        assert_eq!(edge_item.safety_level, SafetyLevel::Optional);
        assert!(!edge_item.default_enabled);

        let start_cat_item = all_items
            .iter()
            .find(|i| i.id == "ui_hide_start_view_category")
            .expect("Missing ui_hide_start_view_category");
        assert_eq!(start_cat_item.os_target, "win11");
        assert_eq!(start_cat_item.safety_level, SafetyLevel::Optional);
        assert!(!start_cat_item.default_enabled);

        let requested = vec![
            "oem_edge_uninstall".to_string(),
            "ui_hide_start_view_category".to_string(),
        ];
        let win10_plan = filter_items_by_os(&requested, "win10", &modules);
        assert_eq!(win10_plan.executable_ids, vec!["oem_edge_uninstall"]);
        assert_eq!(win10_plan.skipped_ids.len(), 1);
        assert_eq!(win10_plan.skipped_ids[0].0, "ui_hide_start_view_category");

        let win11_plan = filter_items_by_os(&requested, "win11", &modules);
        assert_eq!(win11_plan.executable_ids, requested);
        assert!(win11_plan.skipped_ids.is_empty());
    }

    #[test]
    fn find_edge_setup_ignores_webview_and_prefers_x86_browser_folder() {
        let root = std::env::temp_dir().join(format!("meya_edge_test_{}", std::process::id()));
        let _ = remove_dir_all(&root);
        let pf86 = root.join("Program Files (x86)");
        let pf64 = root.join("Program Files");

        // Create EdgeWebView and EdgeCore decoys that must NEVER be selected
        let webview_setup = pf86
            .join("Microsoft")
            .join("EdgeWebView")
            .join("Application")
            .join("131.0.2903.99")
            .join("Installer")
            .join("setup.exe");
        let core_setup = pf86
            .join("Microsoft")
            .join("EdgeCore")
            .join("131.0.2903.99")
            .join("Installer")
            .join("setup.exe");
        create_dir_all(webview_setup.parent().unwrap()).unwrap();
        create_dir_all(core_setup.parent().unwrap()).unwrap();
        write(&webview_setup, b"webview").unwrap();
        write(&core_setup, b"core").unwrap();

        // Only decoys exist -> must return None
        assert_eq!(
            find_edge_setup_in_roots(&[pf86.clone(), pf64.clone()]),
            None
        );

        // Fallback to Program Files when Edge is only installed in 64-bit Program Files
        let pf64_setup = pf64
            .join("Microsoft")
            .join("Edge")
            .join("Application")
            .join("130.0.2849.56")
            .join("Installer")
            .join("setup.exe");
        create_dir_all(pf64_setup.parent().unwrap()).unwrap();
        write(&pf64_setup, b"edge64").unwrap();
        assert_eq!(
            find_edge_setup_in_roots(&[pf86.clone(), pf64.clone()]),
            Some(pf64_setup.clone())
        );

        // Prefer Program Files (x86) and newest version folder when present
        let pf86_old = pf86
            .join("Microsoft")
            .join("Edge")
            .join("Application")
            .join("130.0.2849.46")
            .join("Installer")
            .join("setup.exe");
        let pf86_new = pf86
            .join("Microsoft")
            .join("Edge")
            .join("Application")
            .join("131.0.2903.51")
            .join("Installer")
            .join("setup.exe");
        create_dir_all(pf86_old.parent().unwrap()).unwrap();
        create_dir_all(pf86_new.parent().unwrap()).unwrap();
        write(&pf86_old, b"old").unwrap();
        write(&pf86_new, b"new").unwrap();
        assert_eq!(
            find_edge_setup_in_roots(&[pf86, pf64]),
            Some(pf86_new)
        );

        let _ = remove_dir_all(&root);
    }

    #[test]
    fn final_polish_metadata_levels_and_split_items_match_contract() {
        let modules = get_all_modules();
        let all_items: Vec<_> = modules.iter().flat_map(|m| m.items.iter()).collect();
        assert_eq!(all_items.len(), 53);

        let find_item = |id: &str| {
            all_items
                .iter()
                .find(|item| item.id == id)
                .copied()
                .unwrap_or_else(|| panic!("Missing item '{}'", id))
        };

        for (id, name_vi, name_en) in [
            ("oem_edge_debloat", "Tối ưu Microsoft Edge", "Optimize Microsoft Edge"),
            ("oem_chrome_debloat", "Tối ưu Google Chrome", "Optimize Google Chrome"),
            ("oem_firefox_debloat", "Tối ưu Mozilla Firefox", "Optimize Mozilla Firefox"),
            ("oem_brave_debloat", "Tối ưu Brave Browser", "Optimize Brave Browser"),
        ] {
            let item = find_item(id);
            assert_eq!(item.name_vi, name_vi);
            assert_eq!(item.name_en, name_en);
            assert_eq!(item.safety_level, SafetyLevel::Optional);
            assert!(!item.default_enabled);
        }

        let companion = find_item("oem_block_accessory_bloat");
        assert_eq!(companion.name_vi, "Chặn tự động cài phần mềm đi kèm");
        assert_eq!(companion.name_en, "Block Automatic Companion Apps");

        let loc = find_item("privacy_location_services");
        assert_eq!(loc.os_target, "all");
        assert_eq!(loc.safety_level, SafetyLevel::Optional);
        assert!(!loc.default_enabled);
        assert_eq!(loc.name_vi, "Tắt dịch vụ định vị");
        assert_eq!(loc.name_en, "Disable Location Services");

        let fmd = find_item("privacy_find_my_device");
        assert_eq!(fmd.os_target, "all");
        assert_eq!(fmd.safety_level, SafetyLevel::Optional);
        assert!(!fmd.default_enabled);
        assert_eq!(fmd.name_vi, "Tắt tính năng tìm thiết bị");
        assert_eq!(fmd.name_en, "Disable Find My Device");

        let remote_reg = find_item("svc_disable_remote_registry");
        assert_eq!(remote_reg.safety_level, SafetyLevel::Optional);
        assert!(!remote_reg.default_enabled);

        let sticky = find_item("sys_disable_sticky_keys");
        assert_eq!(sticky.name_vi, "Tắt phím tắt Sticky Keys");
        assert_eq!(sticky.name_en, "Disable Sticky Keys Shortcut");

        let mouse = find_item("sys_disable_mouse_acceleration");
        assert_eq!(mouse.safety_level, SafetyLevel::Recommended);
        assert!(mouse.default_enabled);

        let fast_startup = find_item("sys_disable_fast_startup");
        assert_eq!(fast_startup.name_vi, "Tắt chế độ khởi động nhanh");
        assert_eq!(fast_startup.name_en, "Disable Fast Startup");
        assert_eq!(fast_startup.safety_level, SafetyLevel::Recommended);
        assert!(fast_startup.default_enabled);

        let split_ids = vec![
            "privacy_location_services".to_string(),
            "privacy_find_my_device".to_string(),
        ];
        for os in ["win10", "win11"] {
            let plan = filter_items_by_os(&split_ids, os, &modules);
            assert_eq!(plan.executable_ids, split_ids);
            assert!(plan.skipped_ids.is_empty());
        }
    }

    #[test]
    fn execution_summary_omits_restore_point_and_trailing_period() {
        let (vi, en) = format_execution_messages(12, 0, "Windows 11", false);
        assert_eq!(vi, "Đã áp dụng tối ưu cho 12 mục và lưu bản sao lưu cấu hình");
        assert_eq!(en, "Applied optimization for 12 items and saved backup snapshot");
        assert!(!vi.ends_with('.'));
        assert!(!en.ends_with('.'));

        let (dry_vi, dry_en) = format_execution_messages(5, 1, "Windows 10", true);
        assert!(!dry_vi.ends_with('.'));
        assert!(!dry_en.ends_with('.'));
    }
}
