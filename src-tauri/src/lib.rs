pub mod core;
pub mod features;
pub mod modules;
pub mod winapi;

use core::backup::{
    BackupData, list_backups as core_list_backups, rollback_backup_by_id as core_rollback_backup,
};
use core::engine::{ExecutionResult, is_dry_run, run_optimization_pipeline, set_dry_run};
use core::hardware::{SystemInfo, detect_system_info};
use core::logger::{get_app_data_dir, read_all_logs};
use core::restore_point::{
    FixRestoreResult, RestorePointEntry, RestorePointStatus, check_restore_point_status_sync,
    create_restore_point_manual_sync, fix_restore_point_issues_sync, list_restore_points_sync,
    open_logs_folder_sync, open_system_restore_ui_sync,
};
use features::apps::{
    AppInstallResult, CatalogApp, InstalledWin32App, WingetStatus,
    check_winget_available as core_check_winget_available, get_app_catalog as core_get_app_catalog,
    install_catalog_apps as core_install_catalog_apps,
    list_installed_win32_apps as core_list_installed_win32_apps,
    uninstall_win32_app as core_uninstall_win32_app,
};
use features::cleaner::{
    CleanResult, CleanerCategory, clean_selected_categories, scan_all_cleaner_categories,
};
use features::quick_fixes::run_quick_fix as core_run_quick_fix;
use features::startup::{StartupItem, scan_startup_items, set_startup_item_enabled};
use modules::{DebloatModule, get_all_modules};
use std::fs::File;
use std::io::Write;
use tauri::AppHandle;
use winapi::admin::{elevate_self, is_process_elevated};
use winapi::appx_helper::{
    AppxPackageInfo, remove_appx_packages_batch, scan_installed_appx_packages,
};

#[tauri::command]
fn is_admin() -> bool {
    is_process_elevated()
}

#[tauri::command]
fn elevate_process() -> Result<(), String> {
    elevate_self()
}

#[tauri::command]
async fn get_system_info() -> Result<SystemInfo, String> {
    tauri::async_runtime::spawn_blocking(detect_system_info)
        .await
        .map_err(|e| format!("Lỗi luồng đọc thông tin hệ thống: {}", e))
}

#[tauri::command]
fn get_modules() -> Vec<DebloatModule> {
    get_all_modules()
}

#[tauri::command]
fn get_dry_run_status() -> bool {
    is_dry_run()
}

#[tauri::command]
fn set_dry_run_status(enabled: bool) -> bool {
    set_dry_run(enabled);
    is_dry_run()
}

#[tauri::command]
async fn apply_tweaks(
    app: AppHandle,
    selected_item_ids: Vec<String>,
    dry_run: bool,
) -> Result<ExecutionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        run_optimization_pipeline(app, selected_item_ids, dry_run)
    })
    .await
    .map_err(|e| format!("Lỗi luồng thực thi pipeline tối ưu: {}", e))?
}

#[tauri::command]
async fn rollback_latest(backup_id: Option<String>, dry_run: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || core_rollback_backup(backup_id, dry_run))
        .await
        .map_err(|e| format!("Lỗi luồng thực thi hoàn tác: {}", e))?
}

#[tauri::command]
async fn list_backups() -> Vec<BackupData> {
    tauri::async_runtime::spawn_blocking(core_list_backups)
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn scan_installed_appx() -> Result<Vec<AppxPackageInfo>, String> {
    tauri::async_runtime::spawn_blocking(scan_installed_appx_packages)
        .await
        .map_err(|e| format!("Lỗi luồng quét AppX: {}", e))?
}

#[tauri::command]
async fn remove_custom_appx(package_names: Vec<String>, dry_run: bool) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        remove_appx_packages_batch(&package_names, dry_run)
    })
    .await
    .map_err(|e| format!("Lỗi luồng gỡ AppX: {}", e))?
}

#[tauri::command]
async fn scan_cleaner_items() -> Result<Vec<CleanerCategory>, String> {
    tauri::async_runtime::spawn_blocking(scan_all_cleaner_categories)
        .await
        .map_err(|e| format!("Lỗi luồng quét dọn rác: {}", e))
}

#[tauri::command]
async fn clean_cache_items(
    category_ids: Vec<String>,
    dry_run: bool,
) -> Result<CleanResult, String> {
    tauri::async_runtime::spawn_blocking(move || clean_selected_categories(&category_ids, dry_run))
        .await
        .map_err(|e| format!("Lỗi luồng dọn dẹp bộ nhớ đệm: {}", e))
}

#[tauri::command]
async fn get_startup_items() -> Result<Vec<StartupItem>, String> {
    tauri::async_runtime::spawn_blocking(scan_startup_items)
        .await
        .map_err(|e| format!("Lỗi luồng quét ứng dụng khởi động: {}", e))
}

#[tauri::command]
async fn toggle_startup_item(id: String, enabled: bool, dry_run: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || set_startup_item_enabled(&id, enabled, dry_run))
        .await
        .map_err(|e| format!("Lỗi luồng cập nhật ứng dụng khởi động: {}", e))?
}

#[tauri::command]
async fn run_quick_fix_command(fix_id: String, dry_run: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || core_run_quick_fix(&fix_id, dry_run))
        .await
        .map_err(|e| format!("Lỗi luồng thực thi sửa lỗi nhanh: {}", e))?
}

fn export_diagnostics_sync() -> Result<String, String> {
    let sys_info = detect_system_info();
    let logs = read_all_logs();
    let backups = core_list_backups();
    let is_dry = is_dry_run();
    let admin_status = is_process_elevated();

    let diag_path = get_app_data_dir().join("diagnostics_report.txt");
    let content = format!(
        "===============================================\n\
         MEYA DEBLOAT - BÁO CÁO CHẨN ĐOÁN HỆ THỐNG\n\
         ===============================================\n\
         Thời gian xuất: {}\n\
         Quyền Administrator: {}\n\
         Hệ điều hành: {} ({})\n\
         Phiên bản (Display Version): {}\n\
         Build Number: {}\n\
         Phiên bản SKU (Edition): {} ({})\n\
         Dung lượng RAM: {} GB\n\
         Loại ổ đĩa chính: {}\n\
         Loại máy: {}\n\
         Chế độ Dry-Run hiện tại: {}\n\
         Số bản sao lưu đã tạo: {}\n\n\
         --- LỜI GIẢI THÍCH CẤU HÌNH KHUYÊN DÙNG ---\n\
         {}\n\n\
         --- NHẬT KÝ HOẠT ĐỘNG GẦN ĐÂY ---\n\
         {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        if admin_status {
            "Đã có quyền Admin"
        } else {
            "Quyền người dùng thường"
        },
        sys_info.product_name,
        sys_info.os_family,
        sys_info.display_version,
        sys_info.full_build,
        sys_info.edition,
        sys_info.edition_raw,
        sys_info.ram_gb,
        sys_info.drive_type,
        sys_info.chassis_type,
        is_dry,
        backups.len(),
        sys_info.recommended_preset.explanation_vi,
        logs
    );

    let mut file =
        File::create(&diag_path).map_err(|e| format!("Lỗi tạo file chẩn đoán: {}", e))?;
    file.write_all(content.as_bytes())
        .map_err(|e| format!("Lỗi ghi file chẩn đoán: {}", e))?;

    Ok(diag_path.to_string_lossy().to_string())
}

#[tauri::command]
async fn export_diagnostics() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(export_diagnostics_sync)
        .await
        .map_err(|e| format!("Lỗi luồng xuất chẩn đoán: {}", e))?
}

#[tauri::command]
async fn check_restore_point_status() -> Result<RestorePointStatus, String> {
    tauri::async_runtime::spawn_blocking(check_restore_point_status_sync)
        .await
        .map_err(|e| format!("Lỗi kiểm tra trạng thái Khôi phục: {}", e))
}

#[tauri::command]
async fn fix_restore_point_issues() -> Result<FixRestoreResult, String> {
    tauri::async_runtime::spawn_blocking(fix_restore_point_issues_sync)
        .await
        .map_err(|e| format!("Lỗi luồng sửa lỗi Khôi phục: {}", e))?
}

#[tauri::command]
async fn list_restore_points() -> Result<Vec<RestorePointEntry>, String> {
    tauri::async_runtime::spawn_blocking(list_restore_points_sync)
        .await
        .map_err(|e| format!("Lỗi đọc danh sách Điểm khôi phục: {}", e))?
}

#[tauri::command]
async fn create_restore_point_manual(description: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || create_restore_point_manual_sync(description))
        .await
        .map_err(|e| format!("Lỗi luồng tạo Điểm khôi phục: {}", e))?
}

#[tauri::command]
async fn open_system_restore_ui() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(open_system_restore_ui_sync)
        .await
        .map_err(|e| format!("Lỗi mở trình Khôi phục Windows: {}", e))?
}

#[tauri::command]
async fn open_logs_folder() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(open_logs_folder_sync)
        .await
        .map_err(|e| format!("Lỗi mở thư mục nhật ký: {}", e))?
}

#[tauri::command]
async fn check_winget_available() -> Result<WingetStatus, String> {
    tauri::async_runtime::spawn_blocking(core_check_winget_available)
        .await
        .map_err(|e| format!("Lỗi kiểm tra WinGet: {}", e))
}

#[tauri::command]
fn get_app_catalog() -> Vec<CatalogApp> {
    core_get_app_catalog()
}

#[tauri::command]
async fn install_catalog_apps(app_ids: Vec<String>) -> Result<Vec<AppInstallResult>, String> {
    tauri::async_runtime::spawn_blocking(move || core_install_catalog_apps(app_ids))
        .await
        .map_err(|e| format!("Lỗi luồng cài đặt ứng dụng qua WinGet: {}", e))?
}

#[tauri::command]
async fn list_installed_win32_apps() -> Result<Vec<InstalledWin32App>, String> {
    tauri::async_runtime::spawn_blocking(core_list_installed_win32_apps)
        .await
        .map_err(|e| format!("Lỗi luồng đọc danh sách ứng dụng Win32: {}", e))
}

#[tauri::command]
async fn uninstall_win32_app(uninstall_string: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || core_uninstall_win32_app(uninstall_string))
        .await
        .map_err(|e| format!("Lỗi luồng khởi chạy trình gỡ cài đặt: {}", e))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            core::logger::log_entry("INFO", "Meya Debloat Backend v0.1.0 khởi động thành công.");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            is_admin,
            elevate_process,
            get_system_info,
            get_modules,
            get_dry_run_status,
            set_dry_run_status,
            apply_tweaks,
            rollback_latest,
            list_backups,
            scan_installed_appx,
            remove_custom_appx,
            scan_cleaner_items,
            clean_cache_items,
            get_startup_items,
            toggle_startup_item,
            run_quick_fix_command,
            export_diagnostics,
            check_restore_point_status,
            fix_restore_point_issues,
            list_restore_points,
            create_restore_point_manual,
            open_system_restore_ui,
            open_logs_folder,
            check_winget_available,
            get_app_catalog,
            install_catalog_apps,
            list_installed_win32_apps,
            uninstall_win32_app
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
