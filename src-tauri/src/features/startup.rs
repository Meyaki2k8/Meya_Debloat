use serde::{Deserialize, Serialize};
use std::env;
use std::fs::read_dir;
use std::path::PathBuf;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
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

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const STARTUP_APPROVED_FOLDER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

/// Bộ lọc an toàn: Ẩn hoàn toàn các mục bảo vệ hệ thống và Anti-Cheat khỏi danh sách startup
pub fn is_safety_critical_startup(name: &str, command: &str) -> bool {
    let lower_name = name.to_lowercase();
    let lower_cmd = command.to_lowercase();

    let critical_patterns = [
        "securityhealth",
        "windowsdefender",
        "windefend",
        "riot vanguard",
        "vgtray",
        "vgc",
        "faceit",
        "easyanticheat",
        "eac_eos",
    ];

    critical_patterns.iter().any(|pat| {
        lower_name.contains(pat) || lower_cmd.contains(pat)
    })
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

/// Kiểm tra trạng thái kích hoạt qua nhánh Explorer\StartupApproved (chuẩn Task Manager của Windows)
fn is_approved(root: &RegKey, approved_path: &str, item_name: &str) -> bool {
    if let Ok(approved_key) = root.open_subkey_with_flags(approved_path, KEY_READ) {
        if let Ok(reg_val) = approved_key.get_raw_value(item_name) {
            if !reg_val.bytes.is_empty() {
                // Byte đầu tiên: 0x02 (hoặc 0x00) = Enabled; 0x03 (hoặc 0x01) = Disabled
                let first_byte = reg_val.bytes[0];
                return first_byte % 2 == 0;
            }
        }
    }
    // Mặc định nếu chưa có trong StartupApproved là Enabled
    true
}

/// Ghi trạng thái Bật/Tắt an toàn vào Explorer\StartupApproved (không xóa mất Registry hay file gốc)
fn set_approved_status(root: &RegKey, approved_path: &str, item_name: &str, enable: bool) -> Result<(), String> {
    let (approved_key, _) = root
        .create_subkey_with_flags(approved_path, KEY_WRITE | KEY_READ)
        .map_err(|e| format!("Không thể mở khóa StartupApproved: {}", e))?;

    let first_byte: u8 = if enable { 0x02 } else { 0x03 };
    let mut bytes = vec![first_byte, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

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

/// Quét danh sách phần mềm tự khởi động cùng Windows (Có Safety Filter và Friendly Name)
pub fn scan_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // 1. HKCU\Software\Microsoft\Windows\CurrentVersion\Run
    if let Ok(run_key) = hkcu.open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) {
        for val in run_key.enum_values().flatten() {
            let (raw_name, reg_val) = val;
            if raw_name.is_empty() {
                continue;
            }
            let cmd_str = reg_val.to_string();

            // Safety filter: Ẩn hoàn toàn Windows Defender và Anti-Cheat
            if is_safety_critical_startup(&raw_name, &cmd_str) {
                continue;
            }

            let enabled = is_approved(&hkcu, STARTUP_APPROVED_RUN, &raw_name);
            let display_name = normalize_display_name(&raw_name);

            items.push(StartupItem {
                id: format!("hkcu_run_{}", raw_name),
                name: display_name,
                command: cmd_str,
                location: r"HKCU\...\Run".to_string(),
                enabled,
                scope: "User".to_string(),
            });
        }
    }

    // 2. HKLM\Software\Microsoft\Windows\CurrentVersion\Run
    if let Ok(run_key) = hklm.open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) {
        for val in run_key.enum_values().flatten() {
            let (raw_name, reg_val) = val;
            if raw_name.is_empty() {
                continue;
            }
            let cmd_str = reg_val.to_string();

            // Safety filter: Ẩn hoàn toàn Windows Defender và Anti-Cheat
            if is_safety_critical_startup(&raw_name, &cmd_str) {
                continue;
            }

            // Ưu tiên kiểm tra trong HKLM StartupApproved, nếu không có kiểm tra HKCU
            let enabled = if is_approved(&hklm, STARTUP_APPROVED_RUN, &raw_name) {
                is_approved(&hkcu, STARTUP_APPROVED_RUN, &raw_name)
            } else {
                false
            };
            let display_name = normalize_display_name(&raw_name);

            items.push(StartupItem {
                id: format!("hklm_run_{}", raw_name),
                name: display_name,
                command: cmd_str,
                location: r"HKLM\...\Run".to_string(),
                enabled,
                scope: "System".to_string(),
            });
        }
    }

    // 3. Thư mục Startup người dùng: %APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup
    if let Some(appdata) = env::var_os("APPDATA").map(PathBuf::from) {
        let startup_folder = appdata
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup");

        if startup_folder.is_dir() {
            if let Ok(entries) = read_dir(&startup_folder) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                            if file_name.eq_ignore_ascii_case("desktop.ini") {
                                continue;
                            }
                            let cmd_str = path.to_string_lossy().to_string();

                            // Safety filter
                            if is_safety_critical_startup(file_name, &cmd_str) {
                                continue;
                            }

                            let raw_display = path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or(file_name);
                            let display_name = normalize_display_name(raw_display);
                            let enabled = is_approved(&hkcu, STARTUP_APPROVED_FOLDER, file_name);

                            items.push(StartupItem {
                                id: format!("folder_{}", file_name),
                                name: display_name,
                                command: cmd_str,
                                location: "Startup Folder".to_string(),
                                enabled,
                                scope: "User".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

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
        set_approved_status(&hkcu, STARTUP_APPROVED_RUN, name, enable)?;
    } else if let Some(name) = id.strip_prefix("hklm_run_") {
        // Thử ghi vào HKLM trước nếu có quyền Admin, fallback ghi HKCU
        if set_approved_status(&hklm, STARTUP_APPROVED_RUN, name, enable).is_err() {
            set_approved_status(&hkcu, STARTUP_APPROVED_RUN, name, enable)?;
        }
    } else if let Some(file_name) = id.strip_prefix("folder_") {
        set_approved_status(&hkcu, STARTUP_APPROVED_FOLDER, file_name, enable)?;
    } else {
        return Err(format!("Mã ứng dụng khởi động không xác định: {}", id));
    }

    Ok(())
}
