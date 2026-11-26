use serde::{Deserialize, Serialize};
use sysinfo::{DiskKind, Disks, System};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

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

pub fn detect_system_info() -> SystemInfo {
    // 1. Read Windows Version & Edition via Registry
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut product_name = "Windows 11".to_string();
    let mut edition_raw = "Professional".to_string();
    let mut display_version = "24H2".to_string();
    let mut build_number = "26100".to_string();
    let mut ubr: u32 = 0;

    if let Ok(cur_ver) = hklm.open_subkey_with_flags(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        KEY_READ,
    ) {
        if let Ok(val) = cur_ver.get_value::<String, _>("ProductName") {
            product_name = val;
        }
        if let Ok(val) = cur_ver.get_value::<String, _>("EditionID") {
            edition_raw = val;
        }
        if let Ok(val) = cur_ver.get_value::<String, _>("DisplayVersion") {
            display_version = val;
        }
        if let Ok(val) = cur_ver.get_value::<String, _>("CurrentBuildNumber") {
            build_number = val;
        }
        if let Ok(val) = cur_ver.get_value::<u32, _>("UBR") {
            ubr = val;
        }
    }

    // Sửa lỗi nhận diện hệ điều hành: kiểm tra CurrentBuildNumber >= 22000 thì đổi "Windows 10" thành "Windows 11"
    if let Ok(b_num) = build_number.parse::<u32>() {
        if b_num >= 22000 && product_name.contains("Windows 10") {
            product_name = product_name.replace("Windows 10", "Windows 11");
        }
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

    // 5. Calculate Recommended Preset
    let recommended_preset = compute_recommended_preset(
        &edition,
        ram_gb,
        &drive_type,
        &chassis_type,
    );

    SystemInfo {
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

fn compute_recommended_preset(
    _edition: &str,
    ram_gb: u32,
    drive_type: &str,
    _chassis_type: &str,
) -> RecommendedPreset {
    let is_ssd = drive_type.eq_ignore_ascii_case("SSD");
    let is_low_or_mid_ram = ram_gb <= 16;

    let disable_sysmain_recommended = is_ssd && is_low_or_mid_ram;
    let disable_wsearch_recommended = false;

    let mut recommended_item_ids = vec![
        // Module 1: Windows Apps
        "appx_consumer_junk".to_string(),
        "appx_cloud_content_block".to_string(),
        // Module 2: App & OEM Debloat
        "oem_edge_debloat".to_string(),
        "oem_chrome_debloat".to_string(),
        "oem_firefox_debloat".to_string(),
        "oem_brave_debloat".to_string(),
        "oem_block_accessory_bloat".to_string(),
        // Module 3: Windows AI Cleanup
        "ai_disable_recall".to_string(),
        "ai_disable_click_to_do".to_string(),
        "ai_disable_edge_paint".to_string(),
        "ai_service_fabric_manual".to_string(),
        // Module 4: Background & Telemetry
        "task_telemetry_appraiser".to_string(),
        "task_ceip_consolidator".to_string(),
        "task_disk_diagnostic".to_string(),
        "task_feedback_dmclient".to_string(),
        "telemetry_activity_location".to_string(),
        "svc_disable_wersvc".to_string(),
        "svc_disable_fax".to_string(),
        "svc_disable_remote_registry".to_string(),
        // Module 5: Clean UI
        "ui_disable_lockscreen_ads".to_string(),
        "ui_disable_bing_search".to_string(),
        "ui_disable_widgets".to_string(),
        "ui_hide_settings_home".to_string(),
        "ui_hide_explorer_home_gallery".to_string(),
    ];

    if disable_sysmain_recommended {
        recommended_item_ids.push("svc_disable_sysmain".to_string());
    }

    let explanation_vi = if disable_sysmain_recommended {
        format!(
            "Máy tính trang bị ổ {} và dung lượng RAM {}GB. Khuyến nghị tắt SysMain và các tác vụ chẩn đoán định kỳ để giảm tiến trình ngầm, giải phóng RAM và giảm hao mòn ổ đĩa một cách tự nhiên.",
            drive_type, ram_gb
        )
    } else {
        format!(
            "Máy tính trang bị ổ {} và dung lượng RAM dồi dào ({}GB). Giữ nguyên dịch vụ SysMain, chỉ tắt các tác vụ thu thập chẩn đoán và ứng dụng rác để giải phóng tài nguyên CPU nền.",
            drive_type, ram_gb
        )
    };

    let explanation_en = if disable_sysmain_recommended {
        format!(
            "System detected with {} drive and {}GB RAM. Recommended to optimize SysMain and background diagnostic tasks to reduce background processes and free system resources.",
            drive_type, ram_gb
        )
    } else {
        format!(
            "System detected with {} drive and ample memory ({}GB). Preserving SysMain while cleaning up background diagnostic services and pre-installed bloatware to free CPU resources.",
            drive_type, ram_gb
        )
    };

    RecommendedPreset {
        preset_name: "Cấu hình Khuyên dùng An toàn".to_string(),
        explanation_vi,
        explanation_en,
        recommended_item_ids,
        disable_sysmain_recommended,
        disable_wsearch_recommended,
    }
}
