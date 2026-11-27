use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};

use crate::core::logger::log_entry;
use crate::winapi::process_helper::{ProcessOutput, run_command_with_timeout};

const WINGET_CHECK_TIMEOUT: Duration = Duration::from_secs(15);
const WINGET_INSTALL_TIMEOUT: Duration = Duration::from_secs(300);

// Mã trả về chính thức của WinGet (AppInstallerErrors.h) và Windows Installer
const WINGET_ERROR_UPDATE_NOT_APPLICABLE: i32 = -1978335189; // 0x8A15002B
const WINGET_ERROR_PACKAGE_ALREADY_INSTALLED: i32 = -1978335135; // 0x8A150061
const MSI_ERROR_PRODUCT_VERSION: i32 = 1638;
const MSI_SUCCESS_REBOOT_INITIATED: i32 = 1641;
const MSI_SUCCESS_REBOOT_REQUIRED: i32 = 3010;

const UNINSTALL_KEY_STANDARD: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_KEY_WOW6432: &str =
    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_KEY_HKCU: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WingetStatus {
    pub available: bool,
    pub version: Option<String>,
    pub message_vi: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogApp {
    pub id: String,
    pub category_id: String,
    pub category_vi: String,
    pub category_en: String,
    pub name_vi: String,
    pub name_en: String,
    pub description_vi: String,
    pub description_en: String,
    pub publisher: String,
    pub winget_ids: Vec<String>,
    pub is_bundle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallItemStatus {
    Installed,
    AlreadyInstalled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInstallResult {
    pub app_id: String,
    pub name_vi: String,
    pub name_en: String,
    pub status: InstallItemStatus,
    pub message_vi: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledWin32App {
    pub id: String,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub install_date: Option<String>,
    pub estimated_size_kb: Option<u64>,
    pub uninstall_string: String,
    pub quiet_uninstall_string: Option<String>,
    pub source: String,
    pub is_system_runtime: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUninstallCommand {
    pub program: String,
    pub args: Vec<String>,
}

fn catalog_entry(
    id: &str,
    category_id: &str,
    category_vi: &str,
    category_en: &str,
    name_vi: &str,
    name_en: &str,
    description_vi: &str,
    description_en: &str,
    publisher: &str,
    winget_ids: &[&str],
    is_bundle: bool,
) -> CatalogApp {
    CatalogApp {
        id: id.to_string(),
        category_id: category_id.to_string(),
        category_vi: category_vi.to_string(),
        category_en: category_en.to_string(),
        name_vi: name_vi.to_string(),
        name_en: name_en.to_string(),
        description_vi: description_vi.to_string(),
        description_en: description_en.to_string(),
        publisher: publisher.to_string(),
        winget_ids: winget_ids.iter().map(|s| (*s).to_string()).collect(),
        is_bundle,
    }
}

/// Trả về danh mục 18 ứng dụng phổ biến chia thành 4 nhóm chính
pub fn get_app_catalog() -> Vec<CatalogApp> {
    vec![
        // 1. Trình duyệt (5)
        catalog_entry(
            "brave",
            "browsers",
            "Trình duyệt",
            "Browsers",
            "Brave",
            "Brave",
            "Trình duyệt bảo mật nhân Chromium tích hợp chặn quảng cáo và trình theo dõi mặc định",
            "Privacy-focused Chromium browser with built-in ad and tracker blocking",
            "Brave Software",
            &["Brave.Brave"],
            false,
        ),
        catalog_entry(
            "google_chrome",
            "browsers",
            "Trình duyệt",
            "Browsers",
            "Google Chrome",
            "Google Chrome",
            "Trình duyệt web phổ biến của Google với tốc độ cao và đồng bộ tài khoản",
            "Popular web browser from Google with fast performance and account sync",
            "Google",
            &["Google.Chrome"],
            false,
        ),
        catalog_entry(
            "chromium",
            "browsers",
            "Trình duyệt",
            "Browsers",
            "Chromium",
            "Chromium",
            "Trình duyệt mã nguồn mở nền tảng của Chrome, gọn nhẹ và không kèm dịch vụ Google",
            "Lightweight open-source browser foundation of Chrome without Google services",
            "The Chromium Authors",
            &["Hibbiki.Chromium"],
            false,
        ),
        catalog_entry(
            "microsoft_edge",
            "browsers",
            "Trình duyệt",
            "Browsers",
            "Microsoft Edge",
            "Microsoft Edge",
            "Trình duyệt mặc định trên Windows tối ưu hiệu năng và tiết kiệm bộ nhớ",
            "Default Windows browser optimized for system performance and memory efficiency",
            "Microsoft",
            &["Microsoft.Edge"],
            false,
        ),
        catalog_entry(
            "mozilla_firefox",
            "browsers",
            "Trình duyệt",
            "Browsers",
            "Mozilla Firefox",
            "Mozilla Firefox",
            "Trình duyệt mã nguồn mở độc lập đề cao quyền riêng tư và tùy biến mạnh mẽ",
            "Independent open-source browser focused on privacy and deep customization",
            "Mozilla",
            &["Mozilla.Firefox"],
            false,
        ),
        // 2. Liên lạc (2)
        catalog_entry(
            "discord",
            "communication",
            "Liên lạc",
            "Communication",
            "Discord",
            "Discord",
            "Ứng dụng trò chuyện thoại, video và cộng đồng phổ biến cho game thủ và nhóm làm việc",
            "Voice, video, and community chat app for gaming and team collaboration",
            "Discord Inc.",
            &["Discord.Discord"],
            false,
        ),
        catalog_entry(
            "zalo",
            "communication",
            "Liên lạc",
            "Communication",
            "Zalo",
            "Zalo",
            "Ứng dụng nhắn tin, gọi điện và chia sẻ tệp tin phổ biến tại Việt Nam",
            "Popular messaging, calling, and file-sharing desktop client in Vietnam",
            "VNG Corp",
            &["VNGCorp.Zalo"],
            false,
        ),
        // 3. Microsoft & Runtime (7)
        catalog_entry(
            "dotnet_desktop_6",
            "microsoft_runtime",
            "Microsoft & Runtime",
            "Microsoft & Runtimes",
            ".NET Desktop Runtime 6",
            ".NET Desktop Runtime 6",
            "Thư viện chạy ứng dụng desktop Windows được xây dựng trên nền .NET 6",
            "Runtime environment required to run Windows desktop applications built on .NET 6",
            "Microsoft",
            &["Microsoft.DotNet.DesktopRuntime.6"],
            false,
        ),
        catalog_entry(
            "dotnet_desktop_8",
            "microsoft_runtime",
            "Microsoft & Runtime",
            "Microsoft & Runtimes",
            ".NET Desktop Runtime 8",
            ".NET Desktop Runtime 8",
            "Thư viện chạy ứng dụng desktop Windows được xây dựng trên nền .NET 8 LTS",
            "Runtime environment required to run Windows desktop applications built on .NET 8 LTS",
            "Microsoft",
            &["Microsoft.DotNet.DesktopRuntime.8"],
            false,
        ),
        catalog_entry(
            "dotnet_desktop_9",
            "microsoft_runtime",
            "Microsoft & Runtime",
            "Microsoft & Runtimes",
            ".NET Desktop Runtime 9",
            ".NET Desktop Runtime 9",
            "Thư viện chạy ứng dụng desktop Windows được xây dựng trên nền .NET 9",
            "Runtime environment required to run Windows desktop applications built on .NET 9",
            "Microsoft",
            &["Microsoft.DotNet.DesktopRuntime.9"],
            false,
        ),
        catalog_entry(
            "dotnet_desktop_10",
            "microsoft_runtime",
            "Microsoft & Runtime",
            "Microsoft & Runtimes",
            ".NET Desktop Runtime 10",
            ".NET Desktop Runtime 10",
            "Thư viện chạy ứng dụng desktop Windows thế hệ mới trên nền .NET 10 LTS",
            "Latest LTS runtime environment for Windows desktop applications built on .NET 10",
            "Microsoft",
            &["Microsoft.DotNet.DesktopRuntime.10"],
            false,
        ),
        catalog_entry(
            "powershell",
            "microsoft_runtime",
            "Microsoft & Runtime",
            "Microsoft & Runtimes",
            "PowerShell",
            "PowerShell",
            "Trình dòng lệnh và tự động hóa PowerShell 7 đa nền tảng mới nhất từ Microsoft",
            "Modern cross-platform PowerShell 7 shell and scripting engine from Microsoft",
            "Microsoft",
            &["Microsoft.PowerShell"],
            false,
        ),
        catalog_entry(
            "windows_terminal",
            "microsoft_runtime",
            "Microsoft & Runtime",
            "Microsoft & Runtimes",
            "Windows Terminal",
            "Windows Terminal",
            "Ứng dụng dòng lệnh hiện đại hỗ trợ nhiều thẻ cho PowerShell, CMD và WSL",
            "Modern multi-tab terminal application for PowerShell, CMD, and WSL",
            "Microsoft",
            &["Microsoft.WindowsTerminal"],
            false,
        ),
        catalog_entry(
            "vcredist_aio",
            "microsoft_runtime",
            "Microsoft & Runtime",
            "Microsoft & Runtimes",
            "Visual C++ All in One",
            "Visual C++ All in One",
            "Bộ thư viện Microsoft Visual C++ Redistributable đầy đủ (2005–2022, 32 & 64-bit)",
            "Complete Microsoft Visual C++ Redistributable runtime bundle (2005–2022, 32 & 64-bit)",
            "Microsoft",
            &[
                "Microsoft.VCRedist.2005.x86",
                "Microsoft.VCRedist.2005.x64",
                "Microsoft.VCRedist.2008.x86",
                "Microsoft.VCRedist.2008.x64",
                "Microsoft.VCRedist.2010.x86",
                "Microsoft.VCRedist.2010.x64",
                "Microsoft.VCRedist.2012.x86",
                "Microsoft.VCRedist.2012.x64",
                "Microsoft.VCRedist.2013.x86",
                "Microsoft.VCRedist.2013.x64",
                "Microsoft.VCRedist.2015+.x86",
                "Microsoft.VCRedist.2015+.x64",
            ],
            true,
        ),
        // 4. Tiện ích & Media (4)
        catalog_entry(
            "imageglass",
            "utilities_media",
            "Tiện ích & Media",
            "Utilities & Media",
            "ImageGlass",
            "ImageGlass",
            "Trình xem ảnh gọn nhẹ, hỗ trợ hơn 80 định dạng ảnh thay thế Windows Photos",
            "Lightweight image viewer supporting 80+ formats as a Windows Photos replacement",
            "Duong Dieu Phap",
            &["DuongDieuPhap.ImageGlass"],
            false,
        ),
        catalog_entry(
            "klite_codec_standard",
            "utilities_media",
            "Tiện ích & Media",
            "Utilities & Media",
            "K-Lite Codec Pack (Standard)",
            "K-Lite Codec Pack (Standard)",
            "Bộ giải mã âm thanh và video đầy đủ kèm trình phát Media Player Classic nhẹ nhàng",
            "Complete audio and video codec bundle including the lightweight Media Player Classic",
            "Codec Guide",
            &["CodecGuide.K-LiteCodecPack.Standard"],
            false,
        ),
        catalog_entry(
            "winrar",
            "utilities_media",
            "Tiện ích & Media",
            "Utilities & Media",
            "WinRAR",
            "WinRAR",
            "Công cụ nén và giải nén tệp tin RAR, ZIP kinh điển với hiệu suất ổn định",
            "Classic file archiver supporting RAR and ZIP compression with reliable performance",
            "win.rar GmbH",
            &["RARLab.WinRAR"],
            false,
        ),
        catalog_entry(
            "seven_zip",
            "utilities_media",
            "Tiện ích & Media",
            "Utilities & Media",
            "7-Zip",
            "7-Zip",
            "Phần mềm nén và giải nén mã nguồn mở miễn phí với tỷ lệ nén 7z vượt trội",
            "Free open-source file archiver featuring high-ratio 7z compression",
            "Igor Pavlov",
            &["7zip.7zip"],
            false,
        ),
    ]
}

fn find_winget_candidates() -> Vec<String> {
    let mut candidates = vec!["winget.exe".to_string()];
    if let Some(local_appdata) = std::env::var_os("LOCALAPPDATA") {
        let alias = PathBuf::from(local_appdata)
            .join("Microsoft")
            .join("WindowsApps")
            .join("winget.exe");
        if std::fs::symlink_metadata(&alias).is_ok() {
            let alias_str = alias.to_string_lossy().to_string();
            if !candidates.contains(&alias_str) {
                candidates.push(alias_str);
            }
        }
    }
    candidates
}

fn run_winget_command(args: &[&str], timeout: Duration) -> Result<ProcessOutput, String> {
    let mut last_err = None;
    for exe in find_winget_candidates() {
        match run_command_with_timeout(&exe, args, timeout) {
            Ok(out) => return Ok(out),
            Err(err) => last_err = Some(err),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        "Không tìm thấy tệp thực thi winget.exe trên hệ thống.".to_string()
    }))
}

/// Kiểm tra xem WinGet (App Installer) đã có sẵn trên máy Windows hay chưa
pub fn check_winget_available() -> WingetStatus {
    match run_winget_command(&["--version"], WINGET_CHECK_TIMEOUT) {
        Ok(out) if out.success => {
            let version_text = out.stdout.trim().to_string();
            let version = if version_text.is_empty() {
                None
            } else {
                Some(version_text.clone())
            };
            WingetStatus {
                available: true,
                version: version.clone(),
                message_vi: match &version {
                    Some(v) => format!("WinGet ({}) đã sẵn sàng để cài đặt ứng dụng", v),
                    None => "WinGet đã sẵn sàng để cài đặt ứng dụng".to_string(),
                },
                message_en: match &version {
                    Some(v) => format!("WinGet ({}) is ready to install applications", v),
                    None => "WinGet is ready to install applications".to_string(),
                },
            }
        }
        Ok(out) => {
            let summary = summarize_winget_output(&out.stdout, &out.stderr);
            log_entry(
                "WARN",
                &format!(
                    "Kiểm tra winget --version thất bại (code: {:?}): {}",
                    out.status_code, summary
                ),
            );
            WingetStatus {
                available: false,
                version: None,
                message_vi:
                    "WinGet (App Installer) chưa sẵn sàng hoặc bị vô hiệu hóa trên máy này"
                        .to_string(),
                message_en:
                    "WinGet (App Installer) is not available or disabled on this system"
                        .to_string(),
            }
        }
        Err(err) => {
            log_entry("WARN", &format!("Không thể chạy winget --version: {}", err));
            WingetStatus {
                available: false,
                version: None,
                message_vi:
                    "Chưa phát hiện WinGet (App Installer). Vui lòng cài đặt App Installer từ Microsoft Store"
                        .to_string(),
                message_en:
                    "WinGet (App Installer) was not detected. Please install App Installer from Microsoft Store"
                        .to_string(),
            }
        }
    }
}

fn summarize_winget_output(stdout: &str, stderr: &str) -> String {
    let combined = format!("{}\n{}", stdout, stderr);
    let meaningful: Vec<&str> = combined
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !matches!(*line, "-" | "\\" | "|" | "/")
                && !line.contains('\u{2588}')
                && !line.contains('\u{2592}')
        })
        .collect();

    let picked = if let Some(last) = meaningful.last() {
        if meaningful.len() >= 2 && last.len() < 24 {
            format!("{} | {}", meaningful[meaningful.len() - 2], last)
        } else {
            (*last).to_string()
        }
    } else {
        String::new()
    };

    if picked.chars().count() > 220 {
        let truncated: String = picked.chars().take(217).collect();
        format!("{}...", truncated)
    } else {
        picked
    }
}

fn classify_winget_install_outcome(output: &ProcessOutput) -> (InstallItemStatus, String) {
    let lower_out = format!("{}\n{}", output.stdout, output.stderr).to_lowercase();
    let code = output.status_code;

    if matches!(
        code,
        Some(WINGET_ERROR_UPDATE_NOT_APPLICABLE)
            | Some(WINGET_ERROR_PACKAGE_ALREADY_INSTALLED)
            | Some(MSI_ERROR_PRODUCT_VERSION)
    ) || lower_out.contains("already installed")
        || lower_out.contains("no available upgrade found")
        || lower_out.contains("no newer package versions are available")
        || lower_out.contains("another version of this product is already installed")
    {
        return (InstallItemStatus::AlreadyInstalled, String::new());
    }

    if output.success || matches!(code, Some(MSI_SUCCESS_REBOOT_REQUIRED) | Some(MSI_SUCCESS_REBOOT_INITIATED)) {
        return (InstallItemStatus::Installed, String::new());
    }

    let detail = summarize_winget_output(&output.stdout, &output.stderr);
    let reason = if !detail.is_empty() {
        detail
    } else if let Some(c) = code {
        format!("Mã thoát WinGet: {} (0x{:08X})", c, c as u32)
    } else {
        "Tiến trình cài đặt kết thúc bất thường".to_string()
    };
    (InstallItemStatus::Failed, reason)
}

fn install_single_winget_package(pkg_id: &str) -> (InstallItemStatus, String) {
    let args = [
        "install",
        "--id",
        pkg_id,
        "--exact",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ];

    match run_winget_command(&args, WINGET_INSTALL_TIMEOUT) {
        Ok(out) => classify_winget_install_outcome(&out),
        Err(err) => (InstallItemStatus::Failed, err),
    }
}

/// Cài đặt tuần tự danh sách ứng dụng được chọn trong danh mục qua WinGet
pub fn install_catalog_apps(app_ids: Vec<String>) -> Result<Vec<AppInstallResult>, String> {
    if app_ids.is_empty() {
        return Ok(Vec::new());
    }

    let winget_status = check_winget_available();
    if !winget_status.available {
        return Err(winget_status.message_vi);
    }

    let catalog = get_app_catalog();
    let mut seen_ids = HashSet::new();
    let mut results = Vec::new();

    for app_id in app_ids {
        if !seen_ids.insert(app_id.clone()) {
            continue;
        }

        let Some(app) = catalog.iter().find(|entry| entry.id == app_id) else {
            results.push(AppInstallResult {
                app_id: app_id.clone(),
                name_vi: app_id.clone(),
                name_en: app_id,
                status: InstallItemStatus::Failed,
                message_vi: "Không tìm thấy ứng dụng trong danh mục".to_string(),
                message_en: "Application not found in catalog".to_string(),
            });
            continue;
        };

        log_entry(
            "INFO",
            &format!(
                "Bắt đầu cài đặt '{}' ({} gói WinGet)",
                app.name_en,
                app.winget_ids.len()
            ),
        );

        let mut installed_count = 0usize;
        let mut already_count = 0usize;
        let mut failures: Vec<String> = Vec::new();

        for pkg_id in &app.winget_ids {
            let (pkg_status, detail) = install_single_winget_package(pkg_id);
            match pkg_status {
                InstallItemStatus::Installed => installed_count += 1,
                InstallItemStatus::AlreadyInstalled => already_count += 1,
                InstallItemStatus::Failed => {
                    let msg = if app.winget_ids.len() > 1 {
                        format!("{}: {}", pkg_id, detail)
                    } else {
                        detail
                    };
                    failures.push(msg);
                }
            }
        }

        let total = app.winget_ids.len();
        let (status, message_vi, message_en) = if !failures.is_empty() {
            let concise_error = failures.join("; ");
            log_entry(
                "WARN",
                &format!("Cài đặt '{}' gặp lỗi: {}", app.name_en, concise_error),
            );
            if total > 1 {
                (
                    InstallItemStatus::Failed,
                    format!(
                        "Hoàn tất {}/{} gói ({} cài mới, {} đã có), {} gói lỗi: {}",
                        installed_count + already_count,
                        total,
                        installed_count,
                        already_count,
                        failures.len(),
                        concise_error
                    ),
                    format!(
                        "Completed {}/{} packages ({} installed, {} existing), {} failed: {}",
                        installed_count + already_count,
                        total,
                        installed_count,
                        already_count,
                        failures.len(),
                        concise_error
                    ),
                )
            } else {
                (
                    InstallItemStatus::Failed,
                    format!("Cài đặt thất bại: {}", concise_error),
                    format!("Installation failed: {}", concise_error),
                )
            }
        } else if installed_count > 0 {
            log_entry("INFO", &format!("Đã cài đặt thành công '{}'", app.name_en));
            if total > 1 {
                (
                    InstallItemStatus::Installed,
                    format!(
                        "Đã cài đặt thành công ({} gói mới, {} gói đã có sẵn)",
                        installed_count, already_count
                    ),
                    format!(
                        "Installed successfully ({} newly installed, {} already present)",
                        installed_count, already_count
                    ),
                )
            } else {
                (
                    InstallItemStatus::Installed,
                    "Đã cài đặt thành công".to_string(),
                    "Installed successfully".to_string(),
                )
            }
        } else {
            log_entry(
                "INFO",
                &format!("'{}' đã được cài đặt sẵn trên máy", app.name_en),
            );
            if total > 1 {
                (
                    InstallItemStatus::AlreadyInstalled,
                    format!("Toàn bộ {} gói đã được cài đặt sẵn hoặc ở bản mới nhất", total),
                    format!("All {} packages are already installed or up to date", total),
                )
            } else {
                (
                    InstallItemStatus::AlreadyInstalled,
                    "Đã được cài đặt sẵn hoặc ở phiên bản mới nhất".to_string(),
                    "Already installed or up to date".to_string(),
                )
            }
        };

        results.push(AppInstallResult {
            app_id: app.id.clone(),
            name_vi: app.name_vi.clone(),
            name_en: app.name_en.clone(),
            status,
            message_vi,
            message_en,
        });
    }

    Ok(results)
}

fn read_opt_trimmed_string(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Kiểm tra điều kiện lọc mục Uninstall theo chuẩn Control Panel / Programs and Features
pub fn should_include_win32_entry(
    display_name: Option<&str>,
    uninstall_string: Option<&str>,
    system_component: Option<u32>,
    release_type: Option<&str>,
    parent_key_name: Option<&str>,
) -> bool {
    let Some(name) = display_name.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let _ = name;

    if uninstall_string
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_none()
    {
        return false;
    }

    if system_component == Some(1) {
        return false;
    }

    if parent_key_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some()
    {
        return false;
    }

    if let Some(rel) = release_type.map(str::trim).filter(|s| !s.is_empty()) {
        let lower = rel.to_lowercase();
        if lower == "update"
            || lower == "security update"
            || lower == "hotfix"
            || lower == "service pack"
            || lower == "update rollup"
            || lower.contains("update")
            || lower.contains("hotfix")
            || lower.contains("service pack")
        {
            return false;
        }
    }

    true
}

/// Chuẩn hóa chuỗi InstallDate (YYYYMMDD) sang định dạng YYYY-MM-DD dễ đọc
pub fn normalize_install_date(raw: Option<&str>) -> Option<String> {
    let trimmed = raw.map(str::trim).filter(|s| !s.is_empty())?;
    if trimmed.len() == 8 && trimmed.bytes().all(|b| b.is_ascii_digit()) {
        let year = &trimmed[0..4];
        let month: u32 = trimmed[4..6].parse().ok()?;
        let day: u32 = trimmed[6..8].parse().ok()?;
        if (1..=12).contains(&month) && (1..=31).contains(&day) {
            return Some(format!("{}-{:02}-{:02}", year, month, day));
        }
    }
    Some(trimmed.to_string())
}

/// Đánh dấu các mục runtime/redistributable/driver hệ thống để UI có thể lọc gọn
pub fn is_system_runtime_app(name: &str, publisher: Option<&str>) -> bool {
    let lower_name = name.to_lowercase();
    let _ = publisher;

    if lower_name.contains("visual c++")
        && (lower_name.contains("redistributable") || lower_name.contains("runtime"))
    {
        return true;
    }

    if lower_name.contains("microsoft .net")
        || lower_name.contains(".net desktop runtime")
        || lower_name.contains(".net runtime")
        || lower_name.contains("windows desktop runtime")
        || lower_name.contains("asp.net core")
        || lower_name.contains(".net framework")
    {
        return true;
    }

    lower_name.contains("windows driver package")
        || lower_name.contains("webview2 runtime")
        || lower_name.contains("vulkan run time")
        || lower_name.contains("vulkan runtime")
        || lower_name.contains("nvidia physx system software")
        || lower_name.contains("microsoft xna framework redistributable")
        || lower_name.contains("microsoft silverlight")
        || lower_name.contains("windows sdk")
        || lower_name.contains("windows software development kit")
}

fn scan_uninstall_hive(
    root: &RegKey,
    subkey_path: &str,
    access_flags: u32,
    id_prefix: &str,
    source_label: &str,
    seen_keys: &mut HashSet<(String, String, String)>,
    results: &mut Vec<InstalledWin32App>,
) {
    let Ok(uninstall_key) = root.open_subkey_with_flags(subkey_path, access_flags) else {
        return;
    };

    for subkey_name in uninstall_key.enum_keys().flatten() {
        let Ok(app_key) = uninstall_key.open_subkey_with_flags(&subkey_name, access_flags) else {
            continue;
        };

        let display_name = read_opt_trimmed_string(&app_key, "DisplayName");
        let uninstall_string = read_opt_trimmed_string(&app_key, "UninstallString");
        let system_component = app_key.get_value::<u32, _>("SystemComponent").ok();
        let release_type = read_opt_trimmed_string(&app_key, "ReleaseType");
        let parent_key_name = read_opt_trimmed_string(&app_key, "ParentKeyName");

        if !should_include_win32_entry(
            display_name.as_deref(),
            uninstall_string.as_deref(),
            system_component,
            release_type.as_deref(),
            parent_key_name.as_deref(),
        ) {
            continue;
        }

        let name = display_name.unwrap_or_default();
        let uninstall = uninstall_string.unwrap_or_default();
        let publisher = read_opt_trimmed_string(&app_key, "Publisher");
        let version = read_opt_trimmed_string(&app_key, "DisplayVersion");
        let raw_date = read_opt_trimmed_string(&app_key, "InstallDate");
        let install_date = normalize_install_date(raw_date.as_deref());
        let estimated_size_kb = app_key
            .get_value::<u32, _>("EstimatedSize")
            .ok()
            .filter(|&kb| kb > 0)
            .map(u64::from);
        let quiet_uninstall_string = read_opt_trimmed_string(&app_key, "QuietUninstallString");

        let dedup_key = (
            name.to_lowercase(),
            version.as_deref().unwrap_or("").to_lowercase(),
            uninstall.to_lowercase(),
        );
        if !seen_keys.insert(dedup_key) {
            continue;
        }

        let is_runtime = is_system_runtime_app(&name, publisher.as_deref());

        results.push(InstalledWin32App {
            id: format!("{}:{}", id_prefix, subkey_name),
            name,
            publisher,
            version,
            install_date,
            estimated_size_kb,
            uninstall_string: uninstall,
            quiet_uninstall_string,
            source: source_label.to_string(),
            is_system_runtime: is_runtime,
        });
    }
}

/// Liệt kê toàn bộ phần mềm Win32 đã cài đặt từ 3 nhánh Registry chuẩn Control Panel
pub fn list_installed_win32_apps() -> Vec<InstalledWin32App> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let mut seen_keys = HashSet::new();
    let mut apps = Vec::new();

    scan_uninstall_hive(
        &hklm,
        UNINSTALL_KEY_STANDARD,
        KEY_READ | KEY_WOW64_64KEY,
        "hklm64",
        "HKLM (64-bit)",
        &mut seen_keys,
        &mut apps,
    );

    scan_uninstall_hive(
        &hklm,
        UNINSTALL_KEY_WOW6432,
        KEY_READ,
        "hklm32",
        "HKLM (32-bit)",
        &mut seen_keys,
        &mut apps,
    );

    scan_uninstall_hive(
        &hkcu,
        UNINSTALL_KEY_HKCU,
        KEY_READ,
        "hkcu",
        "HKCU",
        &mut seen_keys,
        &mut apps,
    );

    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });

    apps
}

fn expand_windows_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty() {
                if let Some((_, val)) = std::env::vars()
                    .find(|(k, _)| k.eq_ignore_ascii_case(var_name))
                {
                    out.push_str(&val);
                    rest = &after_start[end + 1..];
                    continue;
                }
            }
            out.push('%');
            out.push_str(var_name);
            out.push('%');
            rest = &after_start[end + 1..];
        } else {
            out.push('%');
            rest = after_start;
            break;
        }
    }

    out.push_str(rest);
    out
}

fn split_windows_args(input: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    args.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }

    if in_quotes {
        return Err("Chuỗi đối số gỡ cài đặt có dấu ngoặc kép chưa đóng.".to_string());
    }

    if has_token {
        args.push(current);
    }

    Ok(args)
}

fn find_unquoted_exe_split(expanded: &str) -> Option<(&str, &str)> {
    let lower = expanded.to_lowercase();
    let mut candidates = Vec::new();
    let mut search_from = 0usize;

    while let Some(rel_idx) = lower[search_from..].find(".exe") {
        let end_idx = search_from + rel_idx + 4;
        let next_is_boundary = expanded[end_idx..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace);
        if next_is_boundary && expanded.is_char_boundary(end_idx) {
            candidates.push(end_idx);
        }
        search_from = end_idx;
    }

    for &end_idx in &candidates {
        let candidate = expanded[..end_idx].trim();
        if Path::new(candidate).is_file() {
            return Some((candidate, expanded[end_idx..].trim_start()));
        }
    }

    if let Some(&first_end) = candidates.first() {
        return Some((
            expanded[..first_end].trim(),
            expanded[first_end..].trim_start(),
        ));
    }

    None
}

fn is_msiexec_program(program: &str) -> bool {
    let file_name = Path::new(program)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(program);
    file_name.eq_ignore_ascii_case("msiexec") || file_name.eq_ignore_ascii_case("msiexec.exe")
}

fn is_forbidden_shell_or_script(program: &str) -> bool {
    let lower = program.trim().to_lowercase();
    let file_name = Path::new(&lower)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&lower);

    matches!(
        file_name,
        "cmd" | "cmd.exe" | "powershell" | "powershell.exe" | "pwsh" | "pwsh.exe"
    ) || lower.ends_with(".bat")
        || lower.ends_with(".cmd")
        || lower.ends_with(".ps1")
}

fn normalize_msiexec_uninstall_args(args: Vec<String>) -> Vec<String> {
    args.into_iter()
        .map(|arg| {
            if arg.eq_ignore_ascii_case("/i") || arg.eq_ignore_ascii_case("-i") {
                "/X".to_string()
            } else if (arg.starts_with("/I")
                || arg.starts_with("/i")
                || arg.starts_with("-I")
                || arg.starts_with("-i"))
                && arg.len() > 2
                && arg[2..].trim_start().starts_with('{')
            {
                format!("/X{}", &arg[2..])
            } else {
                arg
            }
        })
        .collect()
}

/// Phân tích an toàn chuỗi UninstallString trong Registry thành tên thực thi và đối số
pub fn parse_uninstall_command(uninstall_string: &str) -> Result<ParsedUninstallCommand, String> {
    let trimmed = uninstall_string.trim();
    if trimmed.is_empty() {
        return Err("Chuỗi lệnh gỡ cài đặt trống.".to_string());
    }

    let expanded = expand_windows_env_vars(trimmed);
    let (raw_program, raw_rest) = if let Some(after_open) = expanded.strip_prefix('"') {
        let Some(close_idx) = after_open.find('"') else {
            return Err("Chuỗi lệnh gỡ cài đặt có dấu ngoặc kép không hợp lệ.".to_string());
        };
        let prog = after_open[..close_idx].trim().to_string();
        let rest = after_open[close_idx + 1..].trim_start().to_string();
        (prog, rest)
    } else if let Some((prog, rest)) = find_unquoted_exe_split(&expanded) {
        (prog.to_string(), rest.to_string())
    } else if let Some(space_idx) = expanded.find(char::is_whitespace) {
        (
            expanded[..space_idx].trim().to_string(),
            expanded[space_idx..].trim_start().to_string(),
        )
    } else {
        (expanded.trim().to_string(), String::new())
    };

    if raw_program.is_empty() {
        return Err("Không xác định được tệp thực thi trình gỡ cài đặt.".to_string());
    }

    if is_forbidden_shell_or_script(&raw_program) {
        return Err(format!(
            "Từ chối khởi chạy trình thông dịch hoặc script ngoài danh sách cho phép: {}",
            raw_program
        ));
    }

    let mut args = split_windows_args(&raw_rest)?;

    if raw_program.to_lowercase().ends_with(".msi") {
        let mut msi_args = vec!["/X".to_string(), raw_program];
        msi_args.append(&mut args);
        return Ok(ParsedUninstallCommand {
            program: "msiexec.exe".to_string(),
            args: msi_args,
        });
    }

    if is_msiexec_program(&raw_program) {
        args = normalize_msiexec_uninstall_args(args);
    }

    Ok(ParsedUninstallCommand {
        program: raw_program,
        args,
    })
}

/// Khởi chạy trực tiếp trình gỡ cài đặt gốc của phần mềm Win32 (giống Control Panel)
pub fn uninstall_win32_app(uninstall_string: String) -> Result<String, String> {
    let parsed = parse_uninstall_command(&uninstall_string)?;

    let looks_like_path = parsed.program.contains('\\') || parsed.program.contains('/');
    if looks_like_path && !Path::new(&parsed.program).exists() {
        return Err(format!(
            "Không tìm thấy tệp trình gỡ cài đặt tại: {}",
            parsed.program
        ));
    }

    log_entry(
        "INFO",
        &format!(
            "Khởi chạy trình gỡ cài đặt Win32: '{}' với đối số {:?}",
            parsed.program, parsed.args
        ),
    );

    Command::new(&parsed.program)
        .args(&parsed.args)
        .spawn()
        .map_err(|e| {
            if e.raw_os_error() == Some(740) {
                "Trình gỡ cài đặt yêu cầu quyền Quản trị viên (Administrator). Vui lòng nâng quyền ứng dụng rồi thử lại."
                    .to_string()
            } else {
                format!(
                    "Không thể khởi chạy trình gỡ cài đặt '{}': {}",
                    parsed.program, e
                )
            }
        })?;

    let display_exe = Path::new(&parsed.program)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&parsed.program);

    Ok(format!("Đã khởi chạy trình gỡ cài đặt ({})", display_exe))
}

#[cfg(test)]
mod tests {
    use super::{
        InstallItemStatus, classify_winget_install_outcome, get_app_catalog,
        is_system_runtime_app, normalize_install_date, parse_uninstall_command,
        should_include_win32_entry, WINGET_ERROR_PACKAGE_ALREADY_INSTALLED,
        WINGET_ERROR_UPDATE_NOT_APPLICABLE,
    };
    use crate::winapi::process_helper::ProcessOutput;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn catalog_has_18_unique_apps_across_4_groups_and_valid_vcredist_bundle() {
        let catalog = get_app_catalog();
        assert_eq!(catalog.len(), 18, "Danh mục phải có đúng 18 ứng dụng");

        let mut ids = HashSet::new();
        let mut group_counts: HashMap<String, usize> = HashMap::new();

        for app in &catalog {
            assert!(!app.id.trim().is_empty());
            assert!(ids.insert(app.id.clone()), "Trùng ID ứng dụng: {}", app.id);
            assert!(
                !app.winget_ids.is_empty(),
                "Ứng dụng '{}' thiếu WinGet ID",
                app.id
            );
            assert!(
                !app.description_vi.ends_with('.'),
                "description_vi của '{}' không được có dấu chấm cuối",
                app.id
            );
            assert!(
                !app.description_en.ends_with('.'),
                "description_en của '{}' không được có dấu chấm cuối",
                app.id
            );
            *group_counts.entry(app.category_id.clone()).or_insert(0) += 1;
        }

        assert_eq!(group_counts.len(), 4, "Phải có đúng 4 nhóm ứng dụng");
        assert_eq!(group_counts.get("browsers").copied(), Some(5));
        assert_eq!(group_counts.get("communication").copied(), Some(2));
        assert_eq!(group_counts.get("microsoft_runtime").copied(), Some(7));
        assert_eq!(group_counts.get("utilities_media").copied(), Some(4));

        let vcredist = catalog
            .iter()
            .find(|a| a.id == "vcredist_aio")
            .expect("Phải có mục gộp vcredist_aio");
        assert_eq!(vcredist.name_vi, "Visual C++ All in One");
        assert_eq!(vcredist.name_en, "Visual C++ All in One");
        assert!(vcredist.is_bundle);
        assert_eq!(
            vcredist.winget_ids.len(),
            12,
            "Visual C++ All-in-One phải chứa đúng 12 gói x86/x64"
        );

        let expected_vcredist: HashSet<&str> = [
            "Microsoft.VCRedist.2005.x86",
            "Microsoft.VCRedist.2005.x64",
            "Microsoft.VCRedist.2008.x86",
            "Microsoft.VCRedist.2008.x64",
            "Microsoft.VCRedist.2010.x86",
            "Microsoft.VCRedist.2010.x64",
            "Microsoft.VCRedist.2012.x86",
            "Microsoft.VCRedist.2012.x64",
            "Microsoft.VCRedist.2013.x86",
            "Microsoft.VCRedist.2013.x64",
            "Microsoft.VCRedist.2015+.x86",
            "Microsoft.VCRedist.2015+.x64",
        ]
        .into_iter()
        .collect();

        let actual_vcredist: HashSet<&str> =
            vcredist.winget_ids.iter().map(String::as_str).collect();
        assert_eq!(actual_vcredist, expected_vcredist);
    }

    #[test]
    fn parses_quoted_unquoted_and_msiexec_uninstall_strings() {
        // 1. Đường dẫn trong dấu ngoặc kép có khoảng trắng và đối số
        let quoted =
            parse_uninstall_command(r#""C:\Program Files\My App\uninstall.exe" /S --lang="en US""#)
                .expect("Phải parse được chuỗi có dấu ngoặc kép");
        assert_eq!(quoted.program, r"C:\Program Files\My App\uninstall.exe");
        assert_eq!(quoted.args, vec!["/S", "--lang=en US"]);

        // 2. Đường dẫn không ngoặc kép có khoảng trắng và đối số
        let unquoted_with_args = parse_uninstall_command(
            r"C:\Program Files (x86)\Sample App\unins000.exe /SILENT /NORESTART",
        )
        .expect("Phải parse được chuỗi không ngoặc kép có khoảng trắng");
        assert_eq!(
            unquoted_with_args.program,
            r"C:\Program Files (x86)\Sample App\unins000.exe"
        );
        assert_eq!(unquoted_with_args.args, vec!["/SILENT", "/NORESTART"]);

        // 3. Đường dẫn không ngoặc kép không có đối số
        let unquoted_only = parse_uninstall_command(r"C:\Program Files\Sample App\uninstall.exe")
            .expect("Phải parse được đường dẫn không ngoặc kép chỉ có exe");
        assert_eq!(
            unquoted_only.program,
            r"C:\Program Files\Sample App\uninstall.exe"
        );
        assert!(unquoted_only.args.is_empty());

        // 4. msiexec /I{GUID} phải chuyển thành /X{GUID}
        let msi_i_compact =
            parse_uninstall_command("MsiExec.exe /I{12345678-1234-1234-1234-1234567890AB}")
                .expect("Phải parse được msiexec /I{GUID}");
        assert_eq!(msi_i_compact.program, "MsiExec.exe");
        assert_eq!(
            msi_i_compact.args,
            vec!["/X{12345678-1234-1234-1234-1234567890AB}"]
        );

        // 5. msiexec /i {GUID} /qb phải chuyển /i -> /X
        let msi_i_spaced = parse_uninstall_command(
            r"C:\Windows\System32\msiexec.exe /i {12345678-1234-1234-1234-1234567890AB} /qb",
        )
        .expect("Phải parse được msiexec /i {GUID}");
        assert_eq!(msi_i_spaced.program, r"C:\Windows\System32\msiexec.exe");
        assert_eq!(
            msi_i_spaced.args,
            vec!["/X", "{12345678-1234-1234-1234-1234567890AB}", "/qb"]
        );

        // 6. msiexec /X{GUID} giữ nguyên
        let msi_x =
            parse_uninstall_command("MsiExec.exe /X{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}")
                .expect("Phải parse được msiexec /X{GUID}");
        assert_eq!(
            msi_x.args,
            vec!["/X{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}"]
        );

        // 7. Từ chối cmd.exe, powershell.exe, .bat và chuỗi rỗng
        assert!(parse_uninstall_command("").is_err());
        assert!(parse_uninstall_command("cmd.exe /c del foo").is_err());
        assert!(parse_uninstall_command("powershell.exe -File uninstall.ps1").is_err());
        assert!(parse_uninstall_command(r"C:\Temp\uninstall.bat").is_err());
    }

    #[test]
    fn filters_hidden_system_components_patches_and_subcomponents() {
        // Hợp lệ
        assert!(should_include_win32_entry(
            Some("7-Zip 24.08 (x64)"),
            Some(r#""C:\Program Files\7-Zip\Uninstall.exe""#),
            None,
            None,
            None,
        ));
        assert!(should_include_win32_entry(
            Some("Mozilla Firefox"),
            Some(r#""C:\Program Files\Mozilla Firefox\uninstall\helper.exe""#),
            Some(0),
            None,
            None,
        ));

        // SystemComponent = 1 -> ẩn
        assert!(!should_include_win32_entry(
            Some("Hidden Internal Component"),
            Some(r"MsiExec.exe /X{00000000-0000-0000-0000-000000000000}"),
            Some(1),
            None,
            None,
        ));

        // Thiếu DisplayName hoặc UninstallString -> ẩn
        assert!(!should_include_win32_entry(
            None,
            Some("uninstall.exe"),
            None,
            None,
            None,
        ));
        assert!(!should_include_win32_entry(
            Some("   "),
            Some("uninstall.exe"),
            None,
            None,
            None,
        ));
        assert!(!should_include_win32_entry(
            Some("App Without Uninstaller"),
            None,
            None,
            None,
            None,
        ));

        // Bản vá / Update -> ẩn
        assert!(!should_include_win32_entry(
            Some("Security Update for Windows (KB5000000)"),
            Some("wusa.exe /uninstall /kb:5000000"),
            None,
            Some("Security Update"),
            None,
        ));
        assert!(!should_include_win32_entry(
            Some("Hotfix for Tool"),
            Some("hotfix.exe"),
            None,
            Some("Hotfix"),
            None,
        ));

        // Thành phần con (ParentKeyName) -> ẩn
        assert!(!should_include_win32_entry(
            Some("Sub Feature"),
            Some("sub.exe"),
            None,
            None,
            Some("MainProductKey"),
        ));
    }

    #[test]
    fn normalizes_dates_detects_system_runtimes_and_classifies_winget_codes() {
        assert_eq!(
            normalize_install_date(Some("20251127")),
            Some("2025-11-27".to_string())
        );
        assert_eq!(normalize_install_date(Some("   ")), None);
        assert_eq!(
            normalize_install_date(Some("2025-11-27")),
            Some("2025-11-27".to_string())
        );

        assert!(is_system_runtime_app(
            "Microsoft Visual C++ 2015-2022 Redistributable (x64)",
            Some("Microsoft Corporation")
        ));
        assert!(is_system_runtime_app(
            "Microsoft Windows Desktop Runtime - 8.0.10 (x64)",
            Some("Microsoft Corporation")
        ));
        assert!(!is_system_runtime_app("Google Chrome", Some("Google LLC")));
        assert!(!is_system_runtime_app("Paint.NET", Some("dotPDN LLC")));

        let ok_out = ProcessOutput {
            success: true,
            status_code: Some(0),
            stdout: "Successfully installed".to_string(),
            stderr: String::new(),
        };
        assert_eq!(
            classify_winget_install_outcome(&ok_out).0,
            InstallItemStatus::Installed
        );

        let already_out = ProcessOutput {
            success: false,
            status_code: Some(WINGET_ERROR_PACKAGE_ALREADY_INSTALLED),
            stdout: "Found an existing package already installed".to_string(),
            stderr: String::new(),
        };
        assert_eq!(
            classify_winget_install_outcome(&already_out).0,
            InstallItemStatus::AlreadyInstalled
        );

        let no_update_out = ProcessOutput {
            success: false,
            status_code: Some(WINGET_ERROR_UPDATE_NOT_APPLICABLE),
            stdout: "No available upgrade found".to_string(),
            stderr: String::new(),
        };
        assert_eq!(
            classify_winget_install_outcome(&no_update_out).0,
            InstallItemStatus::AlreadyInstalled
        );

        let failed_out = ProcessOutput {
            success: false,
            status_code: Some(-1978335212),
            stdout: "Network connection failed".to_string(),
            stderr: String::new(),
        };
        let (st, msg) = classify_winget_install_outcome(&failed_out);
        assert_eq!(st, InstallItemStatus::Failed);
        assert!(msg.contains("Network connection failed"));
    }
}
