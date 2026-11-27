use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::env;
use std::fs::{read_dir, remove_dir_all, remove_file, symlink_metadata};
use std::path::{Path, PathBuf};

use crate::core::logger::log_entry;

const CHROMIUM_CACHE_SUBDIRS: &[&str] = &[
    "Cache",
    "Cache_Data",
    "Code Cache",
    "GPUCache",
    "DawnCache",
    "DawnWebGPUCache",
    "DawnGraphiteCache",
    "GrShaderCache",
];

const ELECTRON_SIGNAL_DIRS: &[&str] = &[
    "Code Cache",
    "GPUCache",
    "DawnCache",
    "DawnWebGPUCache",
    "DawnGraphiteCache",
    "GrShaderCache",
];

const GECKO_CACHE_SUBDIRS: &[&str] = &[
    "cache2",
    "startupCache",
    "jumpListCache",
    "thumbnails",
    "shader-cache",
];

const THUMBNAIL_PREFIXES: &[&str] = &["thumbcache_", "iconcache_"];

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

fn is_safe_real_dir_meta(meta: &std::fs::Metadata) -> bool {
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    true
}

fn is_safe_real_dir(path: &Path) -> bool {
    let Ok(meta) = symlink_metadata(path) else {
        return false;
    };
    is_safe_real_dir_meta(&meta)
}

fn is_safe_real_file(meta: &std::fs::Metadata) -> bool {
    if !meta.is_file() || meta.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    true
}

fn normalize_path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn push_unique_dir(targets: &mut Vec<PathBuf>, seen: &mut HashSet<String>, candidate: PathBuf) {
    if !is_safe_real_dir(&candidate) {
        return;
    }
    let key = normalize_path_key(&candidate);
    if key.is_empty() || seen.contains(&key) {
        return;
    }
    // Tránh quét trùng lặp khi thư mục cha đã nằm trong danh sách mục tiêu
    let prefix = format!(r"{}\", key);
    if seen.iter().any(|existing| {
        let existing_prefix = format!(r"{}\", existing);
        key.starts_with(&existing_prefix)
    }) {
        return;
    }
    targets.retain(|existing| {
        let existing_key = normalize_path_key(existing);
        if existing_key.starts_with(&prefix) {
            seen.remove(&existing_key);
            false
        } else {
            true
        }
    });
    seen.insert(key);
    targets.push(candidate);
}

/// Quét kích thước và số file bên trong một thư mục bằng std::fs thuần
/// Tự động bỏ qua symlink/junction, lỗi truy cập hoặc file bị khóa
fn scan_directory_inner(dir: &Path) -> (u64, usize) {
    let mut total_size = 0u64;
    let mut file_count = 0usize;

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = symlink_metadata(&path) {
                if is_safe_real_file(&meta) {
                    total_size += meta.len();
                    file_count += 1;
                } else if is_safe_real_dir_meta(&meta) {
                    let (sub_size, sub_count) = scan_directory_inner(&path);
                    total_size += sub_size;
                    file_count += sub_count;
                }
            }
        }
    }

    (total_size, file_count)
}

fn scan_directory(dir: &Path) -> (u64, usize) {
    if !is_safe_real_dir(dir) {
        return (0, 0);
    }

    scan_directory_inner(dir)
}

/// Quét các file khớp pattern trong thư mục (ví dụ thumbcache_*.db)
fn scan_files_with_prefix(dir: &Path, prefixes: &[&str]) -> (u64, usize) {
    let mut total_size = 0u64;
    let mut file_count = 0usize;

    if !is_safe_real_dir(dir) {
        return (0, 0);
    }

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let lower_name = name.to_lowercase();
                let matches = prefixes.iter().any(|prefix| lower_name.starts_with(prefix));
                if matches {
                    if let Ok(meta) = symlink_metadata(&path) {
                        if is_safe_real_file(&meta) {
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

fn get_locallow_appdata() -> Option<PathBuf> {
    env::var_os("USERPROFILE")
        .map(|u| PathBuf::from(u).join("AppData").join("LocalLow"))
        .or_else(|| {
            get_local_appdata().and_then(|local| local.parent().map(|p| p.join("LocalLow")))
        })
}

fn get_appdata() -> Option<PathBuf> {
    env::var_os("APPDATA").map(PathBuf::from)
}

fn get_system_drive() -> String {
    env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string())
}

fn get_system_root() -> PathBuf {
    env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!(r"{}\Windows", get_system_drive())))
}

fn get_program_data() -> PathBuf {
    env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!(r"{}\ProgramData", get_system_drive())))
}

fn collect_chromium_cache_subdirs(
    base_dir: &Path,
    targets: &mut Vec<PathBuf>,
    seen: &mut HashSet<String>,
) {
    for sub in CHROMIUM_CACHE_SUBDIRS {
        let candidate = base_dir.join(sub);
        push_unique_dir(targets, seen, candidate);
    }
}

fn collect_chromium_user_data(
    user_data_dir: &Path,
    targets: &mut Vec<PathBuf>,
    seen: &mut HashSet<String>,
) {
    if !is_safe_real_dir(user_data_dir) {
        return;
    }

    // Root-level safe shader caches inside User Data
    for root_cache in ["GrShaderCache", "ShaderCache", "GraphiteDawnCache"] {
        push_unique_dir(targets, seen, user_data_dir.join(root_cache));
    }

    if let Ok(entries) = read_dir(user_data_dir) {
        for entry in entries.flatten() {
            let profile_dir = entry.path();
            if !is_safe_real_dir(&profile_dir) {
                continue;
            }
            let has_profile_marker = profile_dir.join("Preferences").is_file()
                || CHROMIUM_CACHE_SUBDIRS
                    .iter()
                    .any(|sub| is_safe_real_dir(&profile_dir.join(sub)));
            if has_profile_marker {
                collect_chromium_cache_subdirs(&profile_dir, targets, seen);
            }
        }
    }
}

fn has_electron_cache_markers(dir: &Path) -> bool {
    ELECTRON_SIGNAL_DIRS
        .iter()
        .any(|marker| is_safe_real_dir(&dir.join(marker)))
}

fn collect_electron_app_dir(
    app_dir: &Path,
    targets: &mut Vec<PathBuf>,
    seen: &mut HashSet<String>,
) {
    if !is_safe_real_dir(app_dir) || !has_electron_cache_markers(app_dir) {
        return;
    }

    collect_chromium_cache_subdirs(app_dir, targets, seen);

    let partitions_dir = app_dir.join("Partitions");
    if is_safe_real_dir(&partitions_dir) {
        if let Ok(entries) = read_dir(&partitions_dir) {
            for entry in entries.flatten() {
                let part_dir = entry.path();
                if is_safe_real_dir(&part_dir) {
                    collect_chromium_cache_subdirs(&part_dir, targets, seen);
                }
            }
        }
    }
}

fn collect_gecko_profiles(
    profiles_root: &Path,
    targets: &mut Vec<PathBuf>,
    seen: &mut HashSet<String>,
) {
    if !is_safe_real_dir(profiles_root) {
        return;
    }
    if let Ok(entries) = read_dir(profiles_root) {
        for entry in entries.flatten() {
            let profile = entry.path();
            if is_safe_real_dir(&profile) {
                for sub in GECKO_CACHE_SUBDIRS {
                    push_unique_dir(targets, seen, profile.join(sub));
                }
            }
        }
    }
}

fn is_excluded_appdata_scan_dir(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "microsoft"
            | "windows"
            | "packages"
            | "temp"
            | "crashdumps"
            | "d3dscache"
            | "nvidia"
            | "nvidia corporation"
            | "amd"
            | "intel"
            | "programs"
    )
}

/// Trả về danh sách thư mục rác an toàn cho từng danh mục
fn get_category_target_paths(category_id: &str) -> Vec<PathBuf> {
    let mut targets = Vec::new();
    let mut seen = HashSet::new();

    let local_appdata = get_local_appdata();
    let locallow_appdata = get_locallow_appdata();
    let appdata = get_appdata();
    let win_dir = get_system_root();
    let program_data = get_program_data();

    match category_id {
        "system_temp" => {
            push_unique_dir(&mut targets, &mut seen, env::temp_dir());
            if let Some(ref local) = local_appdata {
                push_unique_dir(&mut targets, &mut seen, local.join("Temp"));
            }
            push_unique_dir(&mut targets, &mut seen, win_dir.join("Temp"));
        }
        "crash_dumps" => {
            if let Some(ref local) = local_appdata {
                push_unique_dir(&mut targets, &mut seen, local.join("CrashDumps"));
                let local_wer = local.join("Microsoft").join("Windows").join("WER");
                for sub in ["ReportArchive", "ReportQueue", "Temp"] {
                    push_unique_dir(&mut targets, &mut seen, local_wer.join(sub));
                }
            }
            push_unique_dir(&mut targets, &mut seen, win_dir.join("Minidump"));

            let pd_wer = program_data.join("Microsoft").join("Windows").join("WER");
            for sub in ["ReportArchive", "ReportQueue", "Temp"] {
                push_unique_dir(&mut targets, &mut seen, pd_wer.join(sub));
            }
        }
        "windows_update_cache" => {
            push_unique_dir(
                &mut targets,
                &mut seen,
                win_dir.join("SoftwareDistribution").join("Download"),
            );
            push_unique_dir(
                &mut targets,
                &mut seen,
                win_dir
                    .join("SoftwareDistribution")
                    .join("DeliveryOptimization")
                    .join("Cache"),
            );
            push_unique_dir(
                &mut targets,
                &mut seen,
                program_data
                    .join("Microsoft")
                    .join("Windows")
                    .join("DeliveryOptimization")
                    .join("Cache"),
            );
        }
        "gpu_shader_cache" => {
            if let Some(ref local) = local_appdata {
                // DirectX Shader Cache
                push_unique_dir(&mut targets, &mut seen, local.join("D3DSCache"));
                // NVIDIA Shader Caches
                push_unique_dir(&mut targets, &mut seen, local.join("NVIDIA").join("DXCache"));
                push_unique_dir(&mut targets, &mut seen, local.join("NVIDIA").join("GLCache"));
                push_unique_dir(
                    &mut targets,
                    &mut seen,
                    local.join("NVIDIA Corporation").join("NV_Cache"),
                );
                // AMD Shader Caches
                push_unique_dir(&mut targets, &mut seen, local.join("AMD").join("DxCache"));
                push_unique_dir(&mut targets, &mut seen, local.join("AMD").join("GLCache"));
                push_unique_dir(&mut targets, &mut seen, local.join("AMD").join("DxcCache"));
                // Intel Shader Cache
                push_unique_dir(
                    &mut targets,
                    &mut seen,
                    local.join("Intel").join("ShaderCache"),
                );
            }
            if let Some(ref locallow) = locallow_appdata {
                push_unique_dir(
                    &mut targets,
                    &mut seen,
                    locallow
                        .join("NVIDIA")
                        .join("PerDriverVersion")
                        .join("DXCache"),
                );
                push_unique_dir(&mut targets, &mut seen, locallow.join("AMD").join("DxCache"));
                push_unique_dir(
                    &mut targets,
                    &mut seen,
                    locallow.join("Intel").join("ShaderCache"),
                );
            }
        }
        "thumbnail_cache" => {
            if let Some(ref local) = local_appdata {
                push_unique_dir(
                    &mut targets,
                    &mut seen,
                    local.join("Microsoft").join("Windows").join("Explorer"),
                );
            }
        }
        "browser_app_cache" => {
            if let Some(ref local) = local_appdata {
                // 1. Trình duyệt nhân Chromium phổ biến
                let known_chromium_user_data = [
                    local.join("Google").join("Chrome").join("User Data"),
                    local.join("Google").join("Chrome Beta").join("User Data"),
                    local.join("Google").join("Chrome Dev").join("User Data"),
                    local.join("Google").join("Chrome SxS").join("User Data"),
                    local.join("Microsoft").join("Edge").join("User Data"),
                    local.join("Microsoft").join("Edge Beta").join("User Data"),
                    local.join("Microsoft").join("Edge Dev").join("User Data"),
                    local
                        .join("BraveSoftware")
                        .join("Brave-Browser")
                        .join("User Data"),
                    local.join("Vivaldi").join("User Data"),
                    local.join("CocCoc").join("Browser").join("User Data"),
                    local.join("Chromium").join("User Data"),
                    local.join("Arc").join("User Data"),
                ];
                for ud in known_chromium_user_data {
                    collect_chromium_user_data(&ud, &mut targets, &mut seen);
                }

                // Tự động quét thêm các trình duyệt Chromium có User Data ở độ sâu 2 trong LocalAppData
                if let Ok(entries) = read_dir(local) {
                    for entry in entries.flatten() {
                        let vendor_dir = entry.path();
                        if !is_safe_real_dir(&vendor_dir) {
                            continue;
                        }
                        let name_lower = entry.file_name().to_string_lossy().to_lowercase();
                        if is_excluded_appdata_scan_dir(&name_lower) {
                            continue;
                        }

                        // Kiểm tra trực tiếp <App>\User Data
                        let direct_ud = vendor_dir.join("User Data");
                        if is_safe_real_dir(&direct_ud) {
                            collect_chromium_user_data(&direct_ud, &mut targets, &mut seen);
                        }

                        // Kiểm tra <Vendor>\<Browser>\User Data
                        if let Ok(sub_entries) = read_dir(&vendor_dir) {
                            for sub_entry in sub_entries.flatten() {
                                let sub_path = sub_entry.path();
                                if is_safe_real_dir(&sub_path) {
                                    let nested_ud = sub_path.join("User Data");
                                    if is_safe_real_dir(&nested_ud) {
                                        collect_chromium_user_data(
                                            &nested_ud,
                                            &mut targets,
                                            &mut seen,
                                        );
                                    }
                                }
                            }
                        }

                        // Electron apps lưu cache trong LocalAppData
                        collect_electron_app_dir(&vendor_dir, &mut targets, &mut seen);
                    }
                }

                // Opera (LocalAppData)
                for opera_dir in [
                    local.join("Opera Software").join("Opera Stable"),
                    local.join("Opera Software").join("Opera GX Stable"),
                ] {
                    if is_safe_real_dir(&opera_dir) {
                        collect_chromium_cache_subdirs(&opera_dir, &mut targets, &mut seen);
                    }
                }

                // 2. Trình duyệt nhân Gecko (LocalAppData\...\Profiles\* chứa cache2, startupCache...)
                let gecko_profile_roots = [
                    local.join("Mozilla").join("Firefox").join("Profiles"),
                    local.join("zen").join("Profiles"),
                    local.join("LibreWolf").join("Profiles"),
                    local.join("Waterfox").join("Profiles"),
                    local.join("Floorp").join("Profiles"),
                    local.join("Thunderbird").join("Profiles"),
                ];
                for root in gecko_profile_roots {
                    collect_gecko_profiles(&root, &mut targets, &mut seen);
                }

                // 3. Các thư mục cache WebView / Chromium nhúng phổ biến trong LocalAppData
                let steam_htmlcache = local.join("Steam").join("htmlcache");
                if is_safe_real_dir(&steam_htmlcache) {
                    collect_chromium_cache_subdirs(&steam_htmlcache, &mut targets, &mut seen);
                }
                let spotify_browser = local.join("Spotify").join("Browser");
                if is_safe_real_dir(&spotify_browser) {
                    collect_chromium_cache_subdirs(&spotify_browser, &mut targets, &mut seen);
                }
            }

            // 4. Tự động quét ứng dụng nền Electron và Opera trong AppData\Roaming
            if let Some(ref roaming) = appdata {
                for opera_dir in [
                    roaming.join("Opera Software").join("Opera Stable"),
                    roaming.join("Opera Software").join("Opera GX Stable"),
                ] {
                    if is_safe_real_dir(&opera_dir) {
                        collect_chromium_cache_subdirs(&opera_dir, &mut targets, &mut seen);
                    }
                }

                let ms_teams = roaming.join("Microsoft").join("Teams");
                collect_electron_app_dir(&ms_teams, &mut targets, &mut seen);

                if let Ok(entries) = read_dir(roaming) {
                    for entry in entries.flatten() {
                        let app_dir = entry.path();
                        if !is_safe_real_dir(&app_dir) {
                            continue;
                        }
                        let name_lower = entry.file_name().to_string_lossy().to_lowercase();
                        if is_excluded_appdata_scan_dir(&name_lower) {
                            continue;
                        }
                        collect_electron_app_dir(&app_dir, &mut targets, &mut seen);
                    }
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
            "Tệp tạm tích tụ từ Windows và các phần mềm hằng ngày, an toàn khi xóa để giải phóng dung lượng",
            "Temporary files left by Windows and installed apps, safe to delete to reclaim disk space",
        ),
        (
            "crash_dumps",
            "Nhật ký lỗi & báo cáo sự cố",
            "Error Logs & Crash Reports",
            "Các tệp kết xuất bộ nhớ sự cố và báo cáo lỗi hệ thống không còn cần thiết",
            "Accumulated system crash dumps and Windows error report archives no longer needed",
        ),
        (
            "windows_update_cache",
            "Bộ nhớ đệm cập nhật Windows",
            "Windows Update Cache",
            "Các gói tải về tạm thời và bộ nhớ đệm phân phối bản cập nhật sau khi đã cài đặt",
            "Downloaded Windows Update packages and delivery cache files left over after installation",
        ),
        (
            "gpu_shader_cache",
            "Bộ nhớ đệm DirectX & GPU",
            "DirectX & GPU Shader Cache",
            "Bộ nhớ đệm shader đồ họa đã biên dịch của DirectX và driver GPU, sẽ tự tái tạo khi cần",
            "Compiled DirectX and graphics driver shader caches, rebuilt automatically when needed",
        ),
        (
            "thumbnail_cache",
            "Bộ nhớ đệm ảnh thu nhỏ",
            "Thumbnail & Icon Cache",
            "Dữ liệu ảnh xem trước và biểu tượng trong File Explorer, tự động tạo lại khi mở thư mục",
            "File Explorer thumbnail and icon preview caches, rebuilt automatically when browsing folders",
        ),
        (
            "browser_app_cache",
            "Bộ nhớ đệm trình duyệt & ứng dụng",
            "Browser & App Cache",
            "Dữ liệu đệm của các trình duyệt và ứng dụng trên máy mà vẫn giữ nguyên mật khẩu, lịch sử và đăng nhập",
            "Cached temporary files from browsers and desktop apps while keeping passwords, history, and logins intact",
        ),
    ];

    let mut results = Vec::new();

    for (id, name_vi, name_en, desc_vi, desc_en) in categories_def {
        let targets = get_category_target_paths(id);
        let mut total_size = 0u64;
        let mut total_count = 0usize;
        let mut string_paths = Vec::new();

        for target in &targets {
            if is_safe_real_dir(target) {
                string_paths.push(target.to_string_lossy().to_string());
                if id == "thumbnail_cache" {
                    let (s, c) = scan_files_with_prefix(target, THUMBNAIL_PREFIXES);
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

/// Xóa nội dung bên trong một thư mục đệ quy, bỏ qua file đang khóa và symlink/junction
fn delete_contents_inside_dir_inner(dir: &Path, dry_run: bool) -> (u64, usize, usize) {
    let mut bytes_freed = 0u64;
    let mut files_deleted = 0usize;
    let mut failed = 0usize;

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = symlink_metadata(&path) {
                if is_safe_real_file(&meta) {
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
                } else if is_safe_real_dir_meta(&meta) {
                    let (sub_bytes, sub_files, sub_failed) =
                        delete_contents_inside_dir_inner(&path, dry_run);
                    bytes_freed += sub_bytes;
                    files_deleted += sub_files;
                    failed += sub_failed;

                    if !dry_run && sub_failed == 0 {
                        // Chỉ xóa thư mục con khi không còn tệp bị khóa bên trong
                        let _ = remove_dir_all(&path);
                    }
                }
            }
        }
    }

    (bytes_freed, files_deleted, failed)
}

fn delete_contents_inside_dir(dir: &Path, dry_run: bool) -> (u64, usize, usize) {
    if !is_safe_real_dir(dir) {
        return (0, 0, 0);
    }

    delete_contents_inside_dir_inner(dir, dry_run)
}

/// Xóa file thumbnail có tiền tố đặc biệt
fn delete_thumbnail_cache_files(
    dir: &Path,
    prefixes: &[&str],
    dry_run: bool,
) -> (u64, usize, usize) {
    let mut bytes_freed = 0u64;
    let mut files_deleted = 0usize;
    let mut failed = 0usize;

    if !is_safe_real_dir(dir) {
        return (0, 0, 0);
    }

    if let Ok(entries) = read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let lower_name = name.to_lowercase();
                let matches = prefixes.iter().any(|prefix| lower_name.starts_with(prefix));
                if matches {
                    if let Ok(meta) = symlink_metadata(&path) {
                        if is_safe_real_file(&meta) {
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
            if is_safe_real_dir(&target) {
                if cat_id == "thumbnail_cache" {
                    let (b, f, err) =
                        delete_thumbnail_cache_files(&target, THUMBNAIL_PREFIXES, dry_run);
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

#[cfg(test)]
mod tests {
    use super::{
        collect_chromium_user_data, collect_electron_app_dir, collect_gecko_profiles,
        delete_contents_inside_dir, push_unique_dir, scan_directory,
    };
    use std::collections::HashSet;
    use std::fs::{create_dir_all, remove_dir_all, write};
    use std::path::PathBuf;

    fn make_temp_test_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "meya_cleaner_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = remove_dir_all(&dir);
        create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn collects_only_safe_caches_and_preserves_cookies_and_passwords() {
        let root = make_temp_test_root("browser_safety");
        let user_data = root.join("User Data");
        let profile = user_data.join("Profile 1");
        create_dir_all(profile.join("Cache").join("Cache_Data")).unwrap();
        create_dir_all(profile.join("Code Cache")).unwrap();
        create_dir_all(profile.join("GPUCache")).unwrap();
        create_dir_all(profile.join("DawnCache")).unwrap();
        create_dir_all(profile.join("Network")).unwrap();

        write(profile.join("Preferences"), b"{}").unwrap();
        write(profile.join("Cookies"), b"keep-cookies").unwrap();
        write(profile.join("Login Data"), b"keep-passwords").unwrap();
        write(profile.join("History"), b"keep-history").unwrap();
        write(profile.join("Cache").join("Cache_Data").join("f_001"), b"12345").unwrap();
        write(profile.join("GPUCache").join("data_0"), b"1234").unwrap();

        let mut targets = Vec::new();
        let mut seen = HashSet::new();
        collect_chromium_user_data(&user_data, &mut targets, &mut seen);

        assert!(targets.iter().all(|p| {
            let s = p.to_string_lossy();
            !s.contains("Cookies")
                && !s.contains("Login")
                && !s.contains("History")
                && !s.contains("Network")
        }));

        // Parent Cache should deduplicate Cache/Cache_Data
        assert_eq!(targets.iter().filter(|p| p.ends_with("Cache")).count(), 1);
        assert_eq!(targets.iter().filter(|p| p.ends_with("Cache_Data")).count(), 0);

        for target in &targets {
            let _ = delete_contents_inside_dir(target, false);
        }
        assert!(profile.join("Cookies").exists());
        assert!(profile.join("Login Data").exists());
        assert!(profile.join("History").exists());
        assert!(!profile.join("Cache").join("Cache_Data").join("f_001").exists());

        let _ = remove_dir_all(&root);
    }

    #[test]
    fn detects_electron_and_gecko_caches_without_touching_sensitive_files() {
        let root = make_temp_test_root("electron_gecko");

        let electron = root.join("SomeElectronApp");
        create_dir_all(electron.join("Code Cache")).unwrap();
        create_dir_all(electron.join("GrShaderCache")).unwrap();
        create_dir_all(electron.join("Local Storage")).unwrap();
        write(electron.join("Code Cache").join("js_1"), b"abc").unwrap();
        write(electron.join("Local Storage").join("session"), b"token").unwrap();

        let gecko = root.join("GeckoProfiles");
        let gecko_prof = gecko.join("abc.default-release");
        create_dir_all(gecko_prof.join("cache2")).unwrap();
        create_dir_all(gecko_prof.join("startupCache")).unwrap();
        write(gecko_prof.join("cache2").join("entry"), b"123456").unwrap();

        let mut targets = Vec::new();
        let mut seen = HashSet::new();
        collect_electron_app_dir(&electron, &mut targets, &mut seen);
        collect_gecko_profiles(&gecko, &mut targets, &mut seen);

        let total_bytes: u64 = targets.iter().map(|t| scan_directory(t).0).sum();
        assert_eq!(total_bytes, 9);
        assert!(targets.iter().all(|p| !p.ends_with("Local Storage")));

        let mut dedup_targets = Vec::new();
        let mut dedup_seen = HashSet::new();
        push_unique_dir(&mut dedup_targets, &mut dedup_seen, electron.join("Code Cache"));
        push_unique_dir(&mut dedup_targets, &mut dedup_seen, electron.join("Code Cache"));
        assert_eq!(dedup_targets.len(), 1);

        let _ = remove_dir_all(&root);
    }
}
