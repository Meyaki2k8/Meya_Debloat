use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs::read_dir;
use std::path::PathBuf;
use winreg::enums::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, KEY_WRITE,
};
use winreg::{RegKey, RegValue};

use crate::core::logger::log_entry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
    pub scope: String,
}

const RUN_KEY_HKCU_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_KEY_HKLM_PATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN32_KEY_HKLM_PATH: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";

const STARTUP_APPROVED_RUN: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const STARTUP_APPROVED_RUN32: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";
const STARTUP_APPROVED_FOLDER: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

const UWP_SYSTEM_APP_DATA_PATH: &str =
    r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
const UWP_REPO_PACKAGES_PATH: &str =
    r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

/// Chỉ giữ bảo vệ ngầm duy nhất cho thành phần bảo mật lõi của Windows (`SecurityHealthSystray`).
/// Hiển thị đầy đủ các ứng dụng khác (bao gồm Anti-Cheat) khớp với Task Manager.
pub fn is_safety_critical_startup(name: &str, command: &str) -> bool {
    let lower_name = name.trim().to_lowercase();
    let lower_cmd = command.to_lowercase();

    lower_cmd.contains("securityhealthsystray")
        || lower_name == "securityhealth"
        || lower_name.contains("securityhealthsystray")
}

/// Phân tích trạng thái Startup Task UWP (`State` DWORD).
/// - `2` -> `Some(true)` (Đang bật)
/// - `0` hoặc `1` -> `Some(false)` (Đã tắt bởi người dùng / mặc định tắt)
/// - `3`, `4`, `5` (khóa bởi chính sách) -> `None` (Bỏ qua)
pub fn parse_uwp_startup_state(state: u32) -> Option<bool> {
    match state {
        2 => Some(true),
        0 | 1 => Some(false),
        _ => None,
    }
}

/// Rút trích `<PackageFamilyName>` từ `<PackageFullName>` trong `AppModel\Repository\Packages`.
pub fn extract_package_family_from_full_name(full_name: &str) -> Option<String> {
    let first_underscore = full_name.find('_')?;
    let last_underscore = full_name.rfind('_')?;
    if first_underscore >= last_underscore {
        return None;
    }
    let pkg_name = &full_name[..first_underscore];
    let pub_id = &full_name[last_underscore + 1..];
    if pkg_name.is_empty() || pub_id.is_empty() {
        return None;
    }
    Some(format!("{}_{}", pkg_name, pub_id))
}

fn split_camel_case_words(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 6);
    let chars: Vec<char> = input.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if idx > 0 && ch.is_uppercase() {
            let prev = chars[idx - 1];
            let next_is_lower = chars.get(idx + 1).is_some_and(|c| c.is_lowercase());
            if prev.is_lowercase() || (prev.is_uppercase() && next_is_lower) {
                out.push(' ');
            }
        }
        out.push(ch);
    }
    out
}

/// Chuẩn hóa tên hiển thị thân thiện cho UWP Startup Task.
pub fn normalize_uwp_display_name(
    package_family_name: &str,
    repo_display_name: Option<&str>,
) -> String {
    if let Some(dn) = repo_display_name.map(str::trim).filter(|s| {
        !s.is_empty() && !s.starts_with("ms-resource:") && !s.starts_with("@{")
    }) {
        return normalize_display_name(dn);
    }

    let base_name = package_family_name
        .rsplit_once('_')
        .map(|(prefix, _)| prefix)
        .unwrap_or(package_family_name);

    match base_name {
        "Microsoft.WindowsTerminal" => return "Windows Terminal".to_string(),
        "Microsoft.MicrosoftEdge" | "Microsoft.MicrosoftEdge.Stable" => {
            return "Microsoft Edge".to_string();
        }
        "Microsoft.YourPhone" | "MicrosoftWindows.CrossDevice" => {
            return "Phone Link".to_string();
        }
        "Microsoft.Todos" => return "Microsoft To Do".to_string(),
        "Microsoft.OutlookForWindows" => return "Microsoft Outlook".to_string(),
        "Microsoft.Teams" | "MSTeams" => return "Microsoft Teams".to_string(),
        "Microsoft.SkypeApp" => return "Skype".to_string(),
        "SpotifyAB.SpotifyMusic" => return "Spotify".to_string(),
        "5319275A.WhatsAppDesktop" => return "WhatsApp".to_string(),
        "TelegramFZLLC.TelegramDesktop" => return "Telegram".to_string(),
        _ => {}
    }

    let cleaned = base_name
        .strip_prefix("Microsoft.")
        .or_else(|| base_name.strip_prefix("MicrosoftWindows."))
        .unwrap_or(base_name);

    let without_vendor = if let Some((vendor, rest)) = cleaned.split_once('.') {
        if vendor.len() >= 6 && vendor.chars().all(|c| c.is_ascii_alphanumeric()) && !rest.is_empty()
        {
            rest
        } else {
            cleaned
        }
    } else {
        cleaned
    };

    let normalized = normalize_display_name(without_vendor);
    if normalized.contains(' ') {
        normalized
    } else {
        split_camel_case_words(&normalized)
    }
}

/// Phân tích ID dạng `uwp_<PackageFamilyName>\<TaskId>`.
pub fn parse_uwp_startup_id(id: &str) -> Option<(&str, &str)> {
    let rest = id.strip_prefix("uwp_")?;
    let (pkg_family, task_id) = rest.split_once('\\')?;
    if pkg_family.is_empty()
        || task_id.is_empty()
        || pkg_family.contains('\\')
        || task_id.contains('\\')
    {
        return None;
    }
    Some((pkg_family, task_id))
}

/// Chuẩn hóa làm đẹp tên hiển thị ứng dụng khởi động
pub fn normalize_display_name(raw_name: &str) -> String {
    let mut name = raw_name.trim().to_string();

    // 1. Cắt tiền tố kỹ thuật electron.app. hoặc com.
    if let Some(stripped) = name.strip_prefix("electron.app.") {
        name = stripped.to_string();
    }
    if let Some(stripped) = name.strip_prefix("com.") {
        name = stripped.to_string();
    }

    // 2. Chuẩn hóa AutoLaunch và các ứng dụng phổ biến
    if name.starts_with("GoogleChromeAutoLaunch_") || name.eq_ignore_ascii_case("Google Chrome") {
        return "Google Chrome".to_string();
    }
    if name.starts_with("GoogleUpdateTaskUser") || name.starts_with("GoogleUpdate") {
        return "Google Update".to_string();
    }
    if name.starts_with("EdgeAutoLaunch_")
        || name.starts_with("MSEdgeAutoLaunch_")
        || name.eq_ignore_ascii_case("Microsoft Edge")
    {
        return "Microsoft Edge".to_string();
    }
    if name.starts_with("BraveAutoLaunch_") || name.eq_ignore_ascii_case("Brave") {
        return "Brave Browser".to_string();
    }
    if name.starts_with("Discord_") || name.eq_ignore_ascii_case("Discord") {
        return "Discord".to_string();
    }
    if name.starts_with("OneDrive") {
        return "Microsoft OneDrive".to_string();
    }
    if name.starts_with("Spotify") {
        return "Spotify".to_string();
    }
    if name.starts_with("Steam") {
        return "Steam".to_string();
    }
    if name.eq_ignore_ascii_case("hulu.hub_app") || name.eq_ignore_ascii_case("hulu") {
        return "Hulu".to_string();
    }

    // 3. Nếu tên có đuôi hash dài (ví dụ App_1a2b3c4d...)
    if let Some((base, suffix)) = name.rsplit_once('_') {
        if suffix.len() >= 8 && suffix.chars().all(|c| c.is_ascii_hexdigit()) {
            name = base.to_string();
        }
    }

    name
}

fn read_approved_flag(
    root: &RegKey,
    approved_path: &str,
    item_name: &str,
    flags: u32,
) -> Option<bool> {
    let approved_key = root
        .open_subkey_with_flags(approved_path, KEY_READ | flags)
        .ok()?;
    let reg_val = approved_key.get_raw_value(item_name).ok()?;
    let first_byte = *reg_val.bytes.first()?;
    // Byte đầu tiên: chẵn (0x00, 0x02, 0x06...) = Enabled; lẻ (0x01, 0x03, 0x07...) = Disabled
    Some(first_byte % 2 == 0)
}

fn is_hkcu_approved(hkcu: &RegKey, approved_path: &str, item_name: &str) -> bool {
    read_approved_flag(hkcu, approved_path, item_name, 0).unwrap_or(true)
}

fn is_hklm_approved(hklm: &RegKey, hkcu: &RegKey, approved_path: &str, item_name: &str) -> bool {
    let hklm_state = read_approved_flag(hklm, approved_path, item_name, KEY_WOW64_64KEY);
    let hkcu_state = read_approved_flag(hkcu, approved_path, item_name, 0);
    !matches!(hklm_state, Some(false)) && !matches!(hkcu_state, Some(false))
}

/// Ghi trạng thái Bật/Tắt an toàn vào Explorer\StartupApproved (không xóa mất Registry hay file gốc)
fn set_approved_status(
    root: &RegKey,
    approved_path: &str,
    item_name: &str,
    enable: bool,
    flags: u32,
) -> Result<(), String> {
    let (approved_key, _) = root
        .create_subkey_with_flags(approved_path, KEY_WRITE | KEY_READ | flags)
        .map_err(|e| format!("Không thể mở khóa StartupApproved: {}", e))?;

    let first_byte: u8 = if enable { 0x02 } else { 0x03 };
    let mut bytes = vec![
        first_byte, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    // Nếu đã tồn tại dữ liệu trước đó, giữ lại phần đuôi timestamp để tương thích tối đa với Task Manager
    if let Ok(existing_val) = approved_key.get_raw_value(item_name) {
        if existing_val.bytes.len() >= 12 {
            bytes = existing_val.bytes;
            bytes[0] = first_byte;
        }
    }

    let reg_val = RegValue {
        vtype: winreg::enums::REG_BINARY,
        bytes,
    };

    approved_key
        .set_raw_value(item_name, &reg_val)
        .map_err(|e| format!("Lỗi ghi trạng thái StartupApproved cho '{}': {}", item_name, e))?;

    Ok(())
}

fn set_hklm_approved_with_fallback(
    hklm: &RegKey,
    hkcu: &RegKey,
    approved_path: &str,
    item_name: &str,
    enable: bool,
) -> Result<(), String> {
    if set_approved_status(hklm, approved_path, item_name, enable, KEY_WOW64_64KEY).is_ok() {
        // Đồng bộ lại bản ghi HKCU nếu từng có ghi đè cục bộ trước đây
        if read_approved_flag(hkcu, approved_path, item_name, 0).is_some() {
            let _ = set_approved_status(hkcu, approved_path, item_name, enable, 0);
        }
        Ok(())
    } else {
        set_approved_status(hkcu, approved_path, item_name, enable, 0)
    }
}

#[allow(clippy::too_many_arguments)]
fn scan_registry_run_key(
    run_root: &RegKey,
    run_path: &str,
    run_flags: u32,
    id_prefix: &str,
    location: &str,
    scope: &str,
    approved_path: &str,
    is_hklm: bool,
    hkcu: &RegKey,
    hklm: &RegKey,
    items: &mut Vec<StartupItem>,
) {
    let Ok(run_key) = run_root.open_subkey_with_flags(run_path, KEY_READ | run_flags) else {
        return;
    };

    for val in run_key.enum_values().flatten() {
        let (raw_name, reg_val) = val;
        if raw_name.is_empty() {
            continue;
        }
        let cmd_str = run_key
            .get_value::<String, _>(&raw_name)
            .unwrap_or_else(|_| reg_val.to_string());

        if is_safety_critical_startup(&raw_name, &cmd_str) {
            continue;
        }

        let enabled = if is_hklm {
            is_hklm_approved(hklm, hkcu, approved_path, &raw_name)
        } else {
            is_hkcu_approved(hkcu, approved_path, &raw_name)
        };
        let display_name = normalize_display_name(&raw_name);

        items.push(StartupItem {
            id: format!("{}{}", id_prefix, raw_name),
            name: display_name,
            command: cmd_str,
            location: location.to_string(),
            enabled,
            scope: scope.to_string(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn scan_startup_folder(
    folder: PathBuf,
    id_prefix: &str,
    location: &str,
    scope: &str,
    is_hklm: bool,
    hkcu: &RegKey,
    hklm: &RegKey,
    items: &mut Vec<StartupItem>,
) {
    if !folder.is_dir() {
        return;
    }
    let Ok(entries) = read_dir(&folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file_name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }

        let cmd_str = path.to_string_lossy().to_string();
        if is_safety_critical_startup(file_name, &cmd_str) {
            continue;
        }

        let raw_display = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file_name);
        let display_name = normalize_display_name(raw_display);
        let enabled = if is_hklm {
            is_hklm_approved(hklm, hkcu, STARTUP_APPROVED_FOLDER, file_name)
        } else {
            is_hkcu_approved(hkcu, STARTUP_APPROVED_FOLDER, file_name)
        };

        items.push(StartupItem {
            id: format!("{}{}", id_prefix, file_name),
            name: display_name,
            command: cmd_str,
            location: location.to_string(),
            enabled,
            scope: scope.to_string(),
        });
    }
}

fn load_installed_uwp_families(hkcu: &RegKey) -> HashMap<String, Option<String>> {
    let mut families = HashMap::new();
    let Ok(packages_key) = hkcu.open_subkey_with_flags(UWP_REPO_PACKAGES_PATH, KEY_READ) else {
        return families;
    };

    for full_name in packages_key.enum_keys().flatten() {
        let Some(family) = extract_package_family_from_full_name(&full_name) else {
            continue;
        };
        let display_name = packages_key
            .open_subkey_with_flags(&full_name, KEY_READ)
            .ok()
            .and_then(|pkg_key| pkg_key.get_value::<String, _>("DisplayName").ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && !s.starts_with("ms-resource:") && !s.starts_with("@{"));

        families
            .entry(family.to_lowercase())
            .and_modify(|existing: &mut Option<String>| {
                if existing.is_none() && display_name.is_some() {
                    *existing = display_name.clone();
                }
            })
            .or_insert(display_name);
    }

    families
}

fn scan_uwp_startup_tasks(hkcu: &RegKey, items: &mut Vec<StartupItem>) {
    let Ok(system_app_data) = hkcu.open_subkey_with_flags(UWP_SYSTEM_APP_DATA_PATH, KEY_READ) else {
        return;
    };

    let installed_families = load_installed_uwp_families(hkcu);

    for pkg_family in system_app_data.enum_keys().flatten() {
        let family_lower = pkg_family.to_lowercase();
        let repo_display_name = if !installed_families.is_empty() {
            let Some(dn) = installed_families.get(&family_lower) else {
                continue;
            };
            dn.as_deref()
        } else {
            None
        };

        let Ok(pkg_key) = system_app_data.open_subkey_with_flags(&pkg_family, KEY_READ) else {
            continue;
        };

        for task_id in pkg_key.enum_keys().flatten() {
            let Ok(task_key) = pkg_key.open_subkey_with_flags(&task_id, KEY_READ) else {
                continue;
            };
            let Ok(state) = task_key.get_value::<u32, _>("State") else {
                continue;
            };
            let Some(enabled) = parse_uwp_startup_state(state) else {
                // Bỏ qua các task bị khóa bởi policy (3 / 4 / 5)
                continue;
            };

            let display_name = normalize_uwp_display_name(&pkg_family, repo_display_name);
            let command = format!(r"AppModel\SystemAppData\{}\{}", pkg_family, task_id);

            if is_safety_critical_startup(&display_name, &command)
                || is_safety_critical_startup(&pkg_family, &task_id)
            {
                continue;
            }

            items.push(StartupItem {
                id: format!("uwp_{}\\{}", pkg_family, task_id),
                name: display_name,
                command,
                location: "UWP Startup Task".to_string(),
                enabled,
                scope: "User".to_string(),
            });
        }
    }
}

/// Quét đầy đủ các nguồn khởi động chuẩn mà Task Manager hiển thị
pub fn scan_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // 1. Registry Run: HKCU, HKLM (64-bit) và HKLM WOW6432Node (32-bit)
    scan_registry_run_key(
        &hkcu,
        RUN_KEY_HKCU_PATH,
        0,
        "hkcu_run_",
        r"HKCU\...\Run",
        "User",
        STARTUP_APPROVED_RUN,
        false,
        &hkcu,
        &hklm,
        &mut items,
    );

    scan_registry_run_key(
        &hklm,
        RUN_KEY_HKLM_PATH,
        KEY_WOW64_64KEY,
        "hklm_run_",
        r"HKLM\...\Run",
        "System",
        STARTUP_APPROVED_RUN,
        true,
        &hkcu,
        &hklm,
        &mut items,
    );

    scan_registry_run_key(
        &hklm,
        RUN32_KEY_HKLM_PATH,
        KEY_WOW64_64KEY,
        "hklm_run32_",
        r"HKLM\...\WOW6432Node\Run",
        "System",
        STARTUP_APPROVED_RUN32,
        true,
        &hkcu,
        &hklm,
        &mut items,
    );

    // 2. Thư mục Startup: User (%APPDATA%) & Common (%ProgramData%)
    if let Some(appdata) = env::var_os("APPDATA").map(PathBuf::from) {
        let user_folder = appdata
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup");
        scan_startup_folder(
            user_folder,
            "folder_",
            "Startup Folder",
            "User",
            false,
            &hkcu,
            &hklm,
            &mut items,
        );
    }

    if let Some(program_data) = env::var_os("ProgramData")
        .map(PathBuf::from)
        .or_else(|| env::var_os("ALLUSERSPROFILE").map(PathBuf::from))
    {
        let common_folder = program_data
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup");
        scan_startup_folder(
            common_folder,
            "common_folder_",
            "Common Startup Folder",
            "System",
            true,
            &hkcu,
            &hklm,
            &mut items,
        );
    }

    // 3. Ứng dụng đóng gói Windows (UWP/AppX Startup Tasks)
    scan_uwp_startup_tasks(&hkcu, &mut items);

    items.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });

    items
}

/// Chuyển đổi trạng thái Bật / Tắt ứng dụng khởi động
pub fn set_startup_item_enabled(id: &str, enable: bool, dry_run: bool) -> Result<(), String> {
    log_entry(
        if dry_run { "DRY_RUN" } else { "INFO" },
        &format!(
            "Chuyển trạng thái ứng dụng khởi động '{}' -> Bật: {} (Dry-Run: {})",
            id, enable, dry_run
        ),
    );

    if dry_run {
        return Ok(());
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    if let Some(name) = id.strip_prefix("hkcu_run_") {
        set_approved_status(&hkcu, STARTUP_APPROVED_RUN, name, enable, 0)?;
    } else if let Some(name) = id.strip_prefix("hklm_run_") {
        set_hklm_approved_with_fallback(&hklm, &hkcu, STARTUP_APPROVED_RUN, name, enable)?;
    } else if let Some(name) = id.strip_prefix("hklm_run32_") {
        set_hklm_approved_with_fallback(&hklm, &hkcu, STARTUP_APPROVED_RUN32, name, enable)?;
    } else if let Some(file_name) = id.strip_prefix("folder_") {
        set_approved_status(&hkcu, STARTUP_APPROVED_FOLDER, file_name, enable, 0)?;
    } else if let Some(file_name) = id.strip_prefix("common_folder_") {
        set_hklm_approved_with_fallback(&hklm, &hkcu, STARTUP_APPROVED_FOLDER, file_name, enable)?;
    } else if let Some((pkg_family, task_id)) = parse_uwp_startup_id(id) {
        let task_path = format!(r"{}\{}\{}", UWP_SYSTEM_APP_DATA_PATH, pkg_family, task_id);
        let task_key = hkcu
            .open_subkey_with_flags(&task_path, KEY_READ | KEY_WRITE)
            .map_err(|e| format!("Không thể mở UWP Startup Task '{}': {}", id, e))?;

        if let Ok(current_state) = task_key.get_value::<u32, _>("State") {
            if parse_uwp_startup_state(current_state).is_none() {
                return Err(format!(
                    "UWP Startup Task '{}' đang bị khóa bởi chính sách hệ thống (State={}).",
                    id, current_state
                ));
            }
        }

        let next_state: u32 = if enable { 2 } else { 1 };
        task_key
            .set_value("State", &next_state)
            .map_err(|e| format!("Lỗi ghi State cho UWP Startup Task '{}': {}", id, e))?;

        if enable && task_key.get_value::<u32, _>("UserEnabledStartupOnce").is_ok() {
            let _ = task_key.set_value("UserEnabledStartupOnce", &1u32);
        }
    } else {
        return Err(format!("Mã ứng dụng khởi động không xác định: {}", id));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        extract_package_family_from_full_name, is_safety_critical_startup,
        normalize_uwp_display_name, parse_uwp_startup_id, parse_uwp_startup_state,
    };

    #[test]
    fn safety_filter_protects_only_security_health_and_shows_anticheat() {
        assert!(is_safety_critical_startup(
            "SecurityHealth",
            r"%windir%\system32\SecurityHealthSystray.exe"
        ));
        assert!(is_safety_critical_startup(
            "SecurityHealthSystray",
            r"C:\Windows\System32\SecurityHealthSystray.exe"
        ));

        // Anti-Cheat items must now be visible just like Task Manager
        assert!(!is_safety_critical_startup(
            "Riot Vanguard",
            r#""C:\Program Files\Riot Vanguard\vgtray.exe""#
        ));
        assert!(!is_safety_critical_startup(
            "FACEIT",
            r"C:\Program Files\FACEIT AC\faceitclient.exe"
        ));
        assert!(!is_safety_critical_startup(
            "EasyAntiCheat",
            "eac_eos.exe"
        ));
        assert!(!is_safety_critical_startup(
            "ACE-Tray",
            r"C:\Program Files\AntiCheatExpert\ACE-Tray.exe"
        ));
    }

    #[test]
    fn uwp_startup_state_parses_user_states_and_skips_policy_locks() {
        assert_eq!(parse_uwp_startup_state(2), Some(true));
        assert_eq!(parse_uwp_startup_state(0), Some(false));
        assert_eq!(parse_uwp_startup_state(1), Some(false));
        assert_eq!(parse_uwp_startup_state(3), None);
        assert_eq!(parse_uwp_startup_state(4), None);
        assert_eq!(parse_uwp_startup_state(5), None);
    }

    #[test]
    fn uwp_package_family_and_id_parsing_handle_real_windows_formats() {
        assert_eq!(
            extract_package_family_from_full_name(
                "Microsoft.WindowsTerminal_1.25.3131.0_x64__8wekyb3d8bbwe"
            ),
            Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe".to_string())
        );
        assert_eq!(
            normalize_uwp_display_name("Microsoft.WindowsTerminal_8wekyb3d8bbwe", None),
            "Windows Terminal"
        );
        assert_eq!(
            parse_uwp_startup_id("uwp_Microsoft.WindowsTerminal_8wekyb3d8bbwe\\StartTerminalOnLoginTask"),
            Some((
                "Microsoft.WindowsTerminal_8wekyb3d8bbwe",
                "StartTerminalOnLoginTask"
            ))
        );
        assert_eq!(parse_uwp_startup_id("uwp_invalid_without_task"), None);
        assert_eq!(parse_uwp_startup_id("uwp_pkg\\task\\extra"), None);
    }
}
