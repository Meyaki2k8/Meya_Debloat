use serde::{Deserialize, Serialize};
use super::logger::log_entry;
use super::process_helper::{run_powershell_script, APPX_TIMEOUT};

/// Danh sách trắng khóa cứng tuyệt đối (Hard Whitelist) các ứng dụng UWP cốt lõi của Windows
/// Tuyệt đối KHÔNG BAO GIỜ hiển thị hay cho phép gỡ bỏ các ứng dụng này
pub const APPX_HARD_WHITELIST: &[&str] = &[
    "Microsoft.WindowsStore",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.EdgeWebView",
    "Microsoft.EdgeWebView2",
    "Microsoft.VCLibs",
    "Microsoft.UI.Xaml",
    "Microsoft.NET.Native",
    "Microsoft.WebpImageExtension",
    "Microsoft.HEIFImageExtension",
    "Microsoft.VP9VideoExtensions",
    "Microsoft.RawImageExtension",
    "Microsoft.GamingServices",
    "Microsoft.XboxIdentityProvider",
    "Microsoft.WindowsTerminal",
    "Microsoft.SecHealthUI",
    "Microsoft.Windows.ShellExperienceHost",
    "Microsoft.Windows.StartMenuExperienceHost",
    "Microsoft.Windows.Search",
    "Microsoft.AccountsControl",
    "Microsoft.BioEnrollment",
    "Microsoft.CredDialogHost",
    "Microsoft.ECApp",
    "Microsoft.LockApp",
];

/// Danh sách các gói UWP rác mặc định thường có trên Windows 11
pub const DEFAULT_JUNK_PACKAGES: &[&str] = &[
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Clipchamp.Clipchamp",
    "Microsoft.549981C3F5F10", // Cortana
    "Microsoft.GetHelp",
    "Microsoft.Getstarted",
    "Microsoft.MicrosoftOfficeHub",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.People",
    "Microsoft.Todos",
    "Microsoft.WindowsFeedbackHub",
    "Microsoft.ZuneMusic",
    "Microsoft.ZuneVideo",
    "MicrosoftTeams",
    "Microsoft.YourPhone",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppxPackageInfo {
    pub name: String,
    pub display_name: String,
    pub package_full_name: String,
    pub is_removable: bool,
    pub is_recommended: bool,
}

#[derive(Deserialize)]
struct RawAppxEntry {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "PackageFullName")]
    package_full_name: Option<String>,
    #[serde(rename = "NonRemovable")]
    non_removable: Option<bool>,
    #[serde(rename = "IsFramework")]
    is_framework: Option<bool>,
}

/// Chuyển đổi tên gói kỹ thuật sang tên hiển thị thân thiện
pub fn get_friendly_app_name(name: &str) -> String {
    match name {
        "Microsoft.BingNews" => "Tin tức & Báo chí (Bing News)".to_string(),
        "Microsoft.BingWeather" => "Thời tiết (Bing Weather)".to_string(),
        "Clipchamp.Clipchamp" => "Trình chỉnh sửa video Clipchamp".to_string(),
        "Microsoft.549981C3F5F10" => "Trợ lý ảo Cortana".to_string(),
        "Microsoft.GetHelp" => "Yêu cầu trợ giúp (Get Help)".to_string(),
        "Microsoft.Getstarted" => "Bắt đầu với Windows (Tips / Get Started)".to_string(),
        "Microsoft.MicrosoftOfficeHub" => "Cổng Office Hub quảng cáo".to_string(),
        "Microsoft.MicrosoftSolitaireCollection" => "Bộ bài Solitaire Collection".to_string(),
        "Microsoft.People" => "Danh bạ People (Lỗi thời)".to_string(),
        "Microsoft.Todos" => "Quản lý việc cần làm Microsoft To Do".to_string(),
        "Microsoft.WindowsFeedbackHub" => "Trung tâm phản hồi (Feedback Hub)".to_string(),
        "Microsoft.ZuneMusic" => "Trình phát nhạc Media Player (Zune Music)".to_string(),
        "Microsoft.ZuneVideo" => "Phim & TV (Films & TV)".to_string(),
        "MicrosoftTeams" => "Microsoft Teams cho cá nhân".to_string(),
        "Microsoft.YourPhone" => "Liên kết điện thoại (Phone Link)".to_string(),
        "Microsoft.OutlookForWindows" => "Microsoft Outlook (Bản mới / Web wrapper)".to_string(),
        "Microsoft.XboxApp" | "Microsoft.GamingApp" => "Ứng dụng Xbox".to_string(),
        "Microsoft.XboxSpeechToTextOverlay" => "Lớp phủ chuyển giọng nói Xbox".to_string(),
        "Microsoft.PowerAutomateDesktop" => "Power Automate Desktop".to_string(),
        "Microsoft.WindowsMaps" => "Bản đồ Windows Maps".to_string(),
        "Microsoft.WindowsSoundRecorder" => "Ghi âm Windows Voice Recorder".to_string(),
        _ => {
            // Rút gọn bớt tiền tố Microsoft.
            if let Some(stripped) = name.strip_prefix("Microsoft.") {
                stripped.to_string()
            } else {
                name.to_string()
            }
        }
    }
}

/// Quét các gói UWP hiện có trên máy tính và lọc qua Whitelist cứng
/// Chạy qua process_helper với CREATE_NO_WINDOW và Timeout 60s
pub fn scan_installed_appx_packages() -> Result<Vec<AppxPackageInfo>, String> {
    let script = r#"Get-AppxPackage -AllUsers | Select-Object Name, PackageFullName, NonRemovable, IsFramework | ConvertTo-Json -Compress"#;

    let output = run_powershell_script(script, APPX_TIMEOUT)
        .map_err(|e| format!("Lỗi khởi chạy PowerShell quét AppX: {}", e))?;

    if !output.success {
        return Err(format!("Lỗi quét gói AppX: {}", output.stderr.trim()));
    }

    let trimmed = output.stdout.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    // PowerShell ConvertTo-Json có thể trả về 1 object hoặc 1 mảng các objects
    let raw_entries: Vec<RawAppxEntry> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).map_err(|e| format!("Lỗi parse mảng AppX JSON: {}", e))?
    } else {
        match serde_json::from_str::<RawAppxEntry>(trimmed) {
            Ok(single) => vec![single],
            Err(e) => return Err(format!("Lỗi parse đối tượng AppX JSON: {}", e)),
        }
    };

    let mut result = Vec::new();
    let mut seen_names = std::collections::HashSet::new();

    for entry in raw_entries {
        let name = match entry.name {
            Some(n) => n,
            None => continue,
        };
        let full_name = entry.package_full_name.unwrap_or_default();
        let is_framework = entry.is_framework.unwrap_or(false);
        let non_removable = entry.non_removable.unwrap_or(false);

        // Bỏ qua nếu là framework hoặc không thể gỡ
        if is_framework || non_removable {
            continue;
        }

        // Bỏ qua nếu nằm trong Whitelist cứng
        let is_whitelisted = APPX_HARD_WHITELIST.iter().any(|wl| {
            name.eq_ignore_ascii_case(wl) || name.to_lowercase().starts_with(&wl.to_lowercase())
        });
        if is_whitelisted {
            continue;
        }

        if !seen_names.insert(name.clone()) {
            continue;
        }

        let is_recommended = DEFAULT_JUNK_PACKAGES
            .iter()
            .any(|junk| name.eq_ignore_ascii_case(junk));

        let display_name = get_friendly_app_name(&name);

        result.push(AppxPackageInfo {
            name,
            display_name,
            package_full_name: full_name,
            is_removable: true,
            is_recommended,
        });
    }

    // Sắp xếp: các gói khuyên gỡ lên đầu, sau đó sắp xếp theo tên hiển thị
    result.sort_by(|a, b| {
        b.is_recommended
            .cmp(&a.is_recommended)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    Ok(result)
}

/// Gộp gỡ danh sách gói AppX 2 lớp vào 1 lần gọi PowerShell duy nhất (Timeout 60s, CREATE_NO_WINDOW)
/// Lớp 1: Gỡ bỏ trên mọi tài khoản người dùng hiện hữu (Remove-AppxPackage -AllUsers)
/// Lớp 2: Gỡ bỏ trong Provisioned image để không tự cài lại sau khi update (Remove-AppxProvisionedPackage -Online)
pub fn remove_appx_packages_batch(package_names: &[String], dry_run: bool) -> Result<usize, String> {
    let mut safe_packages: Vec<String> = Vec::new();

    for pkg in package_names {
        // Kiểm tra an toàn Whitelist cứng một lần nữa tại tầng thực thi (Defense-in-depth)
        let is_whitelisted = APPX_HARD_WHITELIST.iter().any(|wl| {
            pkg.eq_ignore_ascii_case(wl)
                || pkg.to_lowercase().starts_with(&wl.to_lowercase())
        });

        if is_whitelisted {
            log_entry(
                "WARN",
                &format!("Từ chối gỡ bỏ: Ứng dụng '{}' nằm trong danh sách bảo vệ cốt lõi của Windows.", pkg),
            );
        } else {
            safe_packages.push(pkg.clone());
        }
    }

    if safe_packages.is_empty() {
        return Ok(0);
    }

    if dry_run {
        for pkg in &safe_packages {
            log_entry(
                "DRY_RUN",
                &format!("[Dry-Run] Mô phỏng gỡ AppX 2 lớp cho gói: {}", pkg),
            );
        }
        return Ok(safe_packages.len());
    }

    log_entry(
        "INFO",
        &format!("Bắt đầu gỡ gộp 2 lớp cho {} gói ứng dụng UWP...", safe_packages.len()),
    );

    let escaped_pkgs: Vec<String> = safe_packages
        .iter()
        .map(|p| format!("'{}'", p.replace('\'', "''")))
        .collect();
    let pkg_array = escaped_pkgs.join(",");

    let script = format!(
        "$targets = @({}); \
         foreach ($p in $targets) {{ \
             Get-AppxPackage -AllUsers -Name $p -ErrorAction SilentlyContinue | Remove-AppxPackage -AllUsers -ErrorAction SilentlyContinue; \
         }}; \
         Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Where-Object {{ $targets -contains $_.DisplayName }} | Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue",
        pkg_array
    );

    let output = run_powershell_script(&script, APPX_TIMEOUT)
        .map_err(|e| format!("Lỗi thực thi gỡ AppX gộp: {}", e))?;

    if !output.success {
        log_entry(
            "WARN",
            &format!("Cảnh báo trong khi gỡ AppX gộp: {}", output.stderr.trim()),
        );
    }

    log_entry(
        "INFO",
        &format!("Đã hoàn tất lệnh gỡ 2 lớp cho {} gói UWP.", safe_packages.len()),
    );

    Ok(safe_packages.len())
}

/// Gỡ bỏ gói AppX 2 lớp đơn lẻ (tận dụng hàm batch)
pub fn remove_appx_package_twolayer(package_name: &str, dry_run: bool) -> Result<(), String> {
    remove_appx_packages_batch(&[package_name.to_string()], dry_run).map(|_| ())
}
