use serde::{Deserialize, Serialize};
use sysinfo::{DiskKind, Disks, System};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

use crate::modules::{get_all_modules, is_os_target_compatible};

#[repr(C)]
struct SystemPowerStatus {
    _ac_line_status: u8,
    battery_flag: u8,
    _battery_life_percent: u8,
    _system_status_flag: u8,
    _battery_life_time: u32,
    _battery_full_life_time: u32,
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub os_family: String, // "win10" | "win11"
    pub edition: String,
    pub edition_raw: String,
    pub product_name: String,
    pub display_version: String,
    pub build_number: String,
    pub ubr: u32,
    pub full_build: String,
    pub ram_gb: u32,
    pub drive_type: String,
    pub chassis_type: String,
    pub recommended_preset: RecommendedPreset,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendedPreset {
    pub preset_name: String,
    pub explanation_vi: String,
    pub explanation_en: String,
    pub recommended_item_ids: Vec<String>,
    pub disable_sysmain_recommended: bool,
    pub disable_wsearch_recommended: bool,
}

/// Phân loại hệ điều hành thuần theo `CurrentBuildNumber` (không dựa vào `ProductName` trong Registry).
/// Build >= 22000 -> `("win11", "Windows 11")`; Build < 22000 -> `("win10", "Windows 10")`.
pub fn resolve_os_from_build(build_number: &str) -> (&'static str, &'static str) {
    match build_number.trim().parse::<u32>() {
        Ok(b_num) if b_num < 22000 => ("win10", "Windows 10"),
        _ => ("win11", "Windows 11"),
    }
}

pub fn detect_system_info() -> SystemInfo {
    // 1. Đọc CurrentBuildNumber, DisplayVersion, EditionID & UBR từ Registry (không dựa vào ProductName)
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut edition_raw = "Professional".to_string();
    let mut display_version = String::new();
    let mut build_number = "26100".to_string();
    let mut ubr: u32 = 0;

    if let Ok(cur_ver) = hklm.open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        KEY_READ,
    ) {
        if let Ok(val) = cur_ver.get_value::<String, _>("EditionID") {
            edition_raw = val;
        }
        if let Ok(val) = cur_ver.get_value::<String, _>("DisplayVersion") {
            if !val.trim().is_empty() {
                display_version = val;
            }
        }
        if display_version.is_empty() {
            if let Ok(val) = cur_ver.get_value::<String, _>("ReleaseId") {
                if !val.trim().is_empty() {
                    display_version = val;
                }
            }
        }
        if let Ok(val) = cur_ver.get_value::<String, _>("CurrentBuildNumber") {
            if !val.trim().is_empty() {
                build_number = val;
            }
        }
        if let Ok(val) = cur_ver.get_value::<u32, _>("UBR") {
            ubr = val;
        }
    }

    let (os_family_str, display_os_name) = resolve_os_from_build(&build_number);
    let os_family = os_family_str.to_string();
    let product_name = display_os_name.to_string();

    if display_version.is_empty() {
        display_version = if os_family == "win10" {
            "22H2".to_string()
        } else {
            "24H2".to_string()
        };
    }

    let edition = if edition_raw.to_lowercase().contains("core") {
        "Home".to_string()
    } else if edition_raw.to_lowercase().contains("pro") {
        "Pro".to_string()
    } else if edition_raw.to_lowercase().contains("enterprise") {
        "Enterprise".to_string()
    } else {
        edition_raw.clone()
    };

    let full_build = if ubr > 0 {
        format!("{}.{}", build_number, ubr)
    } else {
        build_number.clone()
    };

    // 2. Total RAM via sysinfo
    let mut sys = System::new_all();
    sys.refresh_memory();
    let total_bytes = sys.total_memory();
    let ram_gb = ((total_bytes as f64) / (1024.0 * 1024.0 * 1024.0)).round() as u32;

    // 3. Drive Type (SSD vs HDD) qua sysinfo thuần - 0% powershell
    let drive_type = detect_drive_type();

    // 4. Chassis Type (Laptop vs Desktop) qua Win32 API thuần GetSystemPowerStatus - 0% powershell
    let chassis_type = detect_chassis_type();

    // 5. Calculate Recommended Preset filtered by os_family
    let recommended_preset = compute_recommended_preset(
        &os_family,
        &edition,
        ram_gb,
        &drive_type,
        &chassis_type,
    );

    SystemInfo {
        os_family,
        edition,
        edition_raw,
        product_name,
        display_version,
        build_number,
        ubr,
        full_build,
        ram_gb,
        drive_type,
        chassis_type,
        recommended_preset,
    }
}

fn detect_drive_type() -> String {
    let disks = Disks::new_with_refreshed_list();
    for disk in &disks {
        let mount = disk.mount_point().to_string_lossy();
        if mount.starts_with("C:") || mount.starts_with("c:") {
            return match disk.kind() {
                DiskKind::SSD => "SSD".to_string(),
                DiskKind::HDD => "HDD".to_string(),
                _ => "SSD".to_string(),
            };
        }
    }

    if let Some(first) = disks.first() {
        return match first.kind() {
            DiskKind::SSD => "SSD".to_string(),
            DiskKind::HDD => "HDD".to_string(),
            _ => "SSD".to_string(),
        };
    }

    "SSD".to_string()
}

fn detect_chassis_type() -> String {
    #[cfg(windows)]
    unsafe {
        let mut sps = std::mem::zeroed::<SystemPowerStatus>();
        if GetSystemPowerStatus(&mut sps) != 0 {
            // BatteryFlag != 128 (Không có pin / máy để bàn) && BatteryFlag != 255 (Trạng thái không xác định)
            if sps.battery_flag != 128 && sps.battery_flag != 255 {
                return "Laptop".to_string();
            }
        }
    }

    "Desktop".to_string()
}

pub fn compute_recommended_preset(
    os_family: &str,
    _edition: &str,
    ram_gb: u32,
    drive_type: &str,
    _chassis_type: &str,
) -> RecommendedPreset {
    let is_ssd = drive_type.eq_ignore_ascii_case("SSD");
    let is_low_or_mid_ram = ram_gb <= 16;

    let disable_sysmain_recommended = is_ssd && is_low_or_mid_ram;
    let disable_wsearch_recommended = false;

    let mut recommended_item_ids = Vec::new();
    for module in get_all_modules() {
        for item in module.items {
            if !is_os_target_compatible(&item.os_target, os_family) {
                continue;
            }
            if item.default_enabled
                || (item.id == "svc_disable_sysmain" && disable_sysmain_recommended)
            {
                recommended_item_ids.push(item.id);
            }
        }
    }

    let explanation_vi = if disable_sysmain_recommended {
        format!(
            "Hệ thống dùng ổ {} với {}GB RAM. Khuyến nghị tắt dịch vụ nạp sẵn ứng dụng và các tác vụ nền để tối ưu bộ nhớ",
            drive_type, ram_gb
        )
    } else {
        format!(
            "Hệ thống dùng ổ {} với {}GB RAM. Giữ nguyên dịch vụ nạp sẵn ứng dụng và tập trung dọn tác vụ nền, ứng dụng rác",
            drive_type, ram_gb
        )
    };

    let explanation_en = if disable_sysmain_recommended {
        format!(
            "System uses an {} drive with {}GB RAM. Recommended to disable app preloading and background tasks to free memory",
            drive_type, ram_gb
        )
    } else {
        format!(
            "System uses an {} drive with {}GB RAM. Keeps app preloading enabled while cleaning background tasks and bloatware",
            drive_type, ram_gb
        )
    };

    RecommendedPreset {
        preset_name: "Cấu hình khuyên dùng an toàn".to_string(),
        explanation_vi,
        explanation_en,
        recommended_item_ids,
        disable_sysmain_recommended,
        disable_wsearch_recommended,
    }
}

#[cfg(test)]
mod tests {
    use super::{compute_recommended_preset, resolve_os_from_build};

    #[test]
    fn detects_windows_10_and_11_strictly_from_build_number() {
        assert_eq!(resolve_os_from_build("19045"), ("win10", "Windows 10"));
        assert_eq!(resolve_os_from_build("21999"), ("win10", "Windows 10"));
        assert_eq!(resolve_os_from_build("22000"), ("win11", "Windows 11"));
        assert_eq!(resolve_os_from_build("26100"), ("win11", "Windows 11"));
    }

    #[test]
    fn recommended_preset_filters_items_by_os_family() {
        let win10 = compute_recommended_preset("win10", "Pro", 16, "SSD", "Desktop");
        assert!(win10.recommended_item_ids.contains(&"ui_win10_taskbar_cleanup".to_string()));
        assert!(win10.recommended_item_ids.contains(&"ui_win10_hide_3d_objects".to_string()));
        assert!(win10.recommended_item_ids.contains(&"sys_disable_startup_delay".to_string()));
        assert!(win10.recommended_item_ids.contains(&"privacy_advertising_id".to_string()));
        assert!(win10.recommended_item_ids.contains(&"privacy_input_speech".to_string()));
        assert!(win10.recommended_item_ids.contains(&"privacy_feedback_prompts".to_string()));
        assert!(win10.recommended_item_ids.contains(&"privacy_background_apps".to_string()));
        assert!(win10.recommended_item_ids.contains(&"sys_disable_wifi_sense".to_string()));
        assert!(win10.recommended_item_ids.contains(&"ui_explorer_open_this_pc".to_string()));
        assert!(win10.recommended_item_ids.contains(&"sys_disable_mouse_acceleration".to_string()));
        assert!(win10.recommended_item_ids.contains(&"sys_disable_fast_startup".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"oem_edge_debloat".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"oem_chrome_debloat".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"oem_firefox_debloat".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"oem_brave_debloat".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"privacy_location_services".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"privacy_find_my_device".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"svc_disable_remote_registry".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"sys_disable_setting_sync".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"ai_disable_recall".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"ui_taskbar_end_task".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"oem_edge_uninstall".to_string()));
        assert!(!win10.recommended_item_ids.contains(&"ui_hide_start_view_category".to_string()));

        let win11 = compute_recommended_preset("win11", "Pro", 16, "SSD", "Desktop");
        assert!(win11.recommended_item_ids.contains(&"ai_disable_recall".to_string()));
        assert!(win11.recommended_item_ids.contains(&"ui_taskbar_end_task".to_string()));
        assert!(win11.recommended_item_ids.contains(&"sys_disable_startup_delay".to_string()));
        assert!(win11.recommended_item_ids.contains(&"sys_disable_mouse_acceleration".to_string()));
        assert!(win11.recommended_item_ids.contains(&"sys_disable_fast_startup".to_string()));
        assert!(win11.recommended_item_ids.contains(&"privacy_advertising_id".to_string()));
        assert!(win11.recommended_item_ids.contains(&"privacy_input_speech".to_string()));
        assert!(win11.recommended_item_ids.contains(&"privacy_feedback_prompts".to_string()));
        assert!(win11.recommended_item_ids.contains(&"privacy_background_apps".to_string()));
        assert!(win11.recommended_item_ids.contains(&"sys_disable_wifi_sense".to_string()));
        assert!(win11.recommended_item_ids.contains(&"ui_explorer_open_this_pc".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"oem_edge_debloat".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"oem_chrome_debloat".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"oem_firefox_debloat".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"oem_brave_debloat".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"privacy_location_services".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"privacy_find_my_device".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"svc_disable_remote_registry".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"sys_disable_setting_sync".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"ui_win10_taskbar_cleanup".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"ui_win10_hide_3d_objects".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"oem_edge_uninstall".to_string()));
        assert!(!win11.recommended_item_ids.contains(&"ui_hide_start_view_category".to_string()));
    }
}
