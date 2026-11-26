use serde::{Deserialize, Serialize};
use std::env;
use std::fs::{read_dir, remove_dir_all, remove_file};
use std::path::{Path, PathBuf};

use crate::core::logger::log_entry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanerCategory {
    pub id: String,
    pub name_vi: String,
    pub name_en: String,
    pub description_vi: String,
    pub description_en: String,
    pub total_size_bytes: u64,
    pub file_count: usize,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanResult {
    pub success: bool,
    pub dry_run: bool,
    pub bytes_cleaned: u64,
    pub files_cleaned: usize,
    pub failed_count: usize,
    pub message_vi: String,
    pub message_en: String,
}

/// Quét kích thước và số file bên trong một thư mục bằng std::fs thuần
/// Tự động bỏ qua lỗi truy cập hoặc file bị khóa
fn scan_directory(dir: &Path) -> (u64, usize) {
    let mut total_size = 0u64;
    let mut file_count = 0usize;

    if !dir.is_dir() {
        return (0, 0);
    }

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total_size += meta.len();
                    file_count += 1;
                } else if meta.is_dir() {
                    let (sub_size, sub_count) = scan_directory(&path);
                    total_size += sub_size;
                    file_count += sub_count;
                }
            }
        }
    }

    (total_size, file_count)
}

/// Quét các file khớp pattern trong thư mục (ví dụ thumbcache_*.db)
fn scan_files_with_prefix(dir: &Path, prefixes: &[&str]) -> (u64, usize) {
    let mut total_size = 0u64;
    let mut file_count = 0usize;

    if !dir.is_dir() {
        return (0, 0);
    }

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let matches = prefixes.iter().any(|prefix| name.starts_with(prefix));
                if matches {
                    if let Ok(meta) = entry.metadata() {
                        if meta.is_file() {
                            total_size += meta.len();
                            file_count += 1;
                        }
                    }
                }
            }
        }
    }

    (total_size, file_count)
}

fn get_local_appdata() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

fn get_appdata() -> Option<PathBuf> {
    env::var_os("APPDATA").map(PathBuf::from)
}

fn get_system_drive() -> String {
    env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string())
}

/// Trả về danh sách thư mục rác an toàn cho từng danh mục
fn get_category_target_paths(category_id: &str) -> Vec<PathBuf> {
    let mut targets = Vec::new();
    let local_appdata = get_local_appdata();
    let appdata = get_appdata();
    let sys_drive = get_system_drive();

    match category_id {
        "system_temp" => {
            // User Temp: %TEMP%
            targets.push(env::temp_dir());
            if let Some(ref local) = local_appdata {
                let user_temp = local.join("Temp");
                if !targets.contains(&user_temp) {
                    targets.push(user_temp);
                }
            }
            // System Temp: C:\Windows\Temp
            let win_temp = PathBuf::from(format!(r"{}\Windows\Temp", sys_drive));
            if win_temp.exists() {
                targets.push(win_temp);
            }
        }
        "thumbnail_cache" => {
            // %LOCALAPPDATA%\Microsoft\Windows\Explorer
            if let Some(ref local) = local_appdata {
                let explorer_cache = local.join("Microsoft").join("Windows").join("Explorer");
                if explorer_cache.exists() {
                    targets.push(explorer_cache);
                }
            }
        }
        "crash_dumps" => {
            // %LOCALAPPDATA%\CrashDumps
            if let Some(ref local) = local_appdata {
                let crash_dumps = local.join("CrashDumps");
                if crash_dumps.exists() {
                    targets.push(crash_dumps);
                }
            }
            // C:\ProgramData\Microsoft\Windows\WER\ReportArchive & ReportQueue
            let wer_base = PathBuf::from(format!(r"{}\ProgramData\Microsoft\Windows\WER", sys_drive));
            if wer_base.exists() {
                targets.push(wer_base.join("ReportArchive"));
                targets.push(wer_base.join("ReportQueue"));
                targets.push(wer_base.join("Temp"));
            }
        }
        "browser_app_cache" => {
            // Chỉ xóa các thư mục Cache, Code Cache, GPUCache tuyệt đối không đụng cookies/passwords
            if let Some(ref local) = local_appdata {
                // Google Chrome
                let chrome_base = local.join("Google").join("Chrome").join("User Data").join("Default");
                if chrome_base.exists() {
                    targets.push(chrome_base.join("Cache"));
                    targets.push(chrome_base.join("Code Cache"));
                    targets.push(chrome_base.join("GPUCache"));
                }
                // Microsoft Edge
                let edge_base = local.join("Microsoft").join("Edge").join("User Data").join("Default");
                if edge_base.exists() {
                    targets.push(edge_base.join("Cache"));
                    targets.push(edge_base.join("Code Cache"));
                    targets.push(edge_base.join("GPUCache"));
                }
                // Brave
                let brave_base = local.join("BraveSoftware").join("Brave-Browser").join("User Data").join("Default");
                if brave_base.exists() {
                    targets.push(brave_base.join("Cache"));
                    targets.push(brave_base.join("Code Cache"));
                    targets.push(brave_base.join("GPUCache"));
                }
                // Steam web cache
                let steam_cache = local.join("Steam").join("htmlcache");
                if steam_cache.exists() {
                    targets.push(steam_cache);
                }
            }

            // Discord
            if let Some(ref roaming) = appdata {
                let discord_base = roaming.join("discord");
                if discord_base.exists() {
                    targets.push(discord_base.join("Cache"));
                    targets.push(discord_base.join("Code Cache"));
                    targets.push(discord_base.join("GPUCache"));
                }
            }
        }
        _ => {}
    }

    targets
}

/// Quét toàn bộ các danh mục rác và tính toán chính xác dung lượng (Bytes)
pub fn scan_all_cleaner_categories() -> Vec<CleanerCategory> {
    let categories_def = [
        (
            "system_temp",
            "Tệp tạm hệ thống & người dùng",
            "System & User Temp Files",
            "Các tệp tạm thời tích tụ trong quá trình sử dụng hệ thống và phần mềm, an toàn dọn dẹp để giải phóng dung lượng ổ đĩa.",
            "Temporary files accumulated during everyday system and app usage, safe to delete to reclaim disk space.",
        ),
        (
            "thumbnail_cache",
            "Bộ nhớ đệm ảnh thu nhỏ",
            "Thumbnail Cache",
            "Dữ liệu ảnh xem trước của tệp tin trong File Explorer, Windows sẽ tự động tái tạo mượt mà khi mở lại thư mục.",
            "File Explorer thumbnail preview database, automatically rebuilt by Windows when folders are reopened.",
        ),
        (
            "crash_dumps",
            "Nhật ký lỗi & Báo cáo sự cố",
            "Error Logs & Crash Reports",
            "Các tệp ghi nhận sự cố phần mềm cũ và nhật ký tự động không còn giá trị sử dụng.",
            "Old application crash records and system error logs no longer needed for troubleshooting.",
        ),
        (
            "browser_app_cache",
            "Bộ nhớ đệm trình duyệt & ứng dụng",
            "Browser & App Cache",
            "Dữ liệu lướt web tạm thời của Chrome, Edge, Brave, Discord và Steam. Giữ nguyên 100% mật khẩu, lịch sử và tài khoản đã đăng nhập.",
            "Temporary web cache files for Chrome, Edge, Brave, Discord, and Steam. Keeps all saved passwords, logins, and history completely intact.",
        ),
    ];

    let mut results = Vec::new();

    for (id, name_vi, name_en, desc_vi, desc_en) in categories_def {
        let targets = get_category_target_paths(id);
        let mut total_size = 0u64;
        let mut total_count = 0usize;
        let mut string_paths = Vec::new();

        for target in &targets {
            if target.exists() {
                string_paths.push(target.to_string_lossy().to_string());
                if id == "thumbnail_cache" {
                    let (s, c) = scan_files_with_prefix(target, &["thumbcache_", "iconcache_"]);
                    total_size += s;
                    total_count += c;
                } else {
                    let (s, c) = scan_directory(target);
                    total_size += s;
                    total_count += c;
                }
            }
        }

        results.push(CleanerCategory {
            id: id.to_string(),
            name_vi: name_vi.to_string(),
            name_en: name_en.to_string(),
            description_vi: desc_vi.to_string(),
            description_en: desc_en.to_string(),
            total_size_bytes: total_size,
            file_count: total_count,
            paths: string_paths,
        });
    }

    results
}

/// Xóa nội dung bên trong một thư mục đệ quy, bỏ qua file đang khóa
fn delete_contents_inside_dir(dir: &Path, dry_run: bool) -> (u64, usize, usize) {
    let mut bytes_freed = 0u64;
    let mut files_deleted = 0usize;
    let mut failed = 0usize;

    if !dir.is_dir() {
        return (0, 0, 0);
    }

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    let size = meta.len();
                    if dry_run {
                        bytes_freed += size;
                        files_deleted += 1;
                    } else {
                        match remove_file(&path) {
                            Ok(_) => {
                                bytes_freed += size;
                                files_deleted += 1;
                            }
                            Err(_) => {
                                failed += 1;
                            }
                        }
                    }
                } else if meta.is_dir() {
                    let (sub_bytes, sub_files, sub_failed) = delete_contents_inside_dir(&path, dry_run);
                    bytes_freed += sub_bytes;
                    files_deleted += sub_files;
                    failed += sub_failed;

                    if !dry_run {
                        // Thử xóa thư mục con rỗng, nếu thất bại (do chứa file bị khóa) thì bỏ qua
                        let _ = remove_dir_all(&path);
                    }
                }
            }
        }
    }

    (bytes_freed, files_deleted, failed)
}

/// Xóa file thumbnail có tiền tố đặc biệt
fn delete_thumbnail_cache_files(dir: &Path, prefixes: &[&str], dry_run: bool) -> (u64, usize, usize) {
    let mut bytes_freed = 0u64;
    let mut files_deleted = 0usize;
    let mut failed = 0usize;

    if !dir.is_dir() {
        return (0, 0, 0);
    }

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let matches = prefixes.iter().any(|prefix| name.starts_with(prefix));
                if matches {
                    if let Ok(meta) = entry.metadata() {
                        if meta.is_file() {
                            let size = meta.len();
                            if dry_run {
                                bytes_freed += size;
                                files_deleted += 1;
                            } else {
                                match remove_file(&path) {
                                    Ok(_) => {
                                        bytes_freed += size;
                                        files_deleted += 1;
                                    }
                                    Err(_) => {
                                        failed += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    (bytes_freed, files_deleted, failed)
}

/// Dọn dẹp các danh mục rác được chọn
pub fn clean_selected_categories(category_ids: &[String], dry_run: bool) -> CleanResult {
    let mut total_bytes = 0u64;
    let mut total_files = 0usize;
    let mut total_failed = 0usize;

    log_entry(
        if dry_run { "DRY_RUN" } else { "INFO" },
        &format!(
            "Bắt đầu dọn dẹp {} danh mục bộ nhớ đệm. Dry-Run: {}",
            category_ids.len(),
            dry_run
        ),
    );

    for cat_id in category_ids {
        let targets = get_category_target_paths(cat_id);
        for target in targets {
            if target.exists() {
                if cat_id == "thumbnail_cache" {
                    let (b, f, err) = delete_thumbnail_cache_files(&target, &["thumbcache_", "iconcache_"], dry_run);
                    total_bytes += b;
                    total_files += f;
                    total_failed += err;
                } else {
                    let (b, f, err) = delete_contents_inside_dir(&target, dry_run);
                    total_bytes += b;
                    total_files += f;
                    total_failed += err;
                }
            }
        }
    }

    let mb_freed = (total_bytes as f64) / (1024.0 * 1024.0);
    let log_msg = format!(
        "{} Đã dọn dẹp: {:.2} MB ({} tệp), bỏ qua {} tệp đang sử dụng.",
        if dry_run { "[Dry-Run]" } else { "[Live]" },
        mb_freed,
        total_files,
        total_failed
    );
    log_entry(if dry_run { "DRY_RUN" } else { "INFO" }, &log_msg);

    CleanResult {
        success: true,
        dry_run,
        bytes_cleaned: total_bytes,
        files_cleaned: total_files,
        failed_count: total_failed,
        message_vi: if dry_run {
            format!(
                "Mô phỏng hoàn tất! Dự kiến giải phóng {:.2} MB ({} tệp tin). Không có tệp nào bị xóa thật.",
                mb_freed, total_files
            )
        } else {
            format!(
                "Dọn dẹp thành công! Đã giải phóng {:.2} MB ({} tệp tin rác). Đã tự động bỏ qua {} tệp đang mở.",
                mb_freed, total_files, total_failed
            )
        },
        message_en: if dry_run {
            format!(
                "Simulation complete! Estimated to free {:.2} MB ({} files). No files were deleted.",
                mb_freed, total_files
            )
        } else {
            format!(
                "Cleanup succeeded! Freed {:.2} MB ({} junk files). Safely skipped {} files currently in use.",
                mb_freed, total_files, total_failed
            )
        },
    }
}
