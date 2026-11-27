use super::types::{DebloatItem, DebloatModule, SafetyLevel};

pub fn get_appx_module() -> DebloatModule {
    DebloatModule {
        id: "module_appx".to_string(),
        os_target: "all".to_string(),
        name_vi: "Dọn dẹp ứng dụng Windows".to_string(),
        name_en: "Windows Apps Debloat".to_string(),
        description_vi: "Gỡ sạch các ứng dụng UWP rác cài sẵn cho cả tài khoản hiện tại và bộ cấp phép hệ thống (Provisioned), chặn tự cài lại ứng dụng tài trợ".to_string(),
        description_en: "Cleanly removes pre-installed UWP bloatware across user accounts and system provisioned image, blocking auto-reinstallation".to_string(),
        icon: "Package".to_string(),
        items: vec![
            DebloatItem {
                id: "appx_consumer_junk".to_string(),
                module_id: "module_appx".to_string(),
                os_target: "all".to_string(),
                name_vi: "Gỡ các ứng dụng cài sẵn không cần thiết (2 lớp)".to_string(),
                name_en: "Remove Pre-Installed Consumer Bloatware (Two-Layer)".to_string(),
                description_vi: "Gỡ bỏ các ứng dụng giải trí, tin tức, 3D và tiện ích thừa trên Windows 10 & 11. Luôn khóa bảo vệ Microsoft Store, Winget, Camera, Calculator, Photos, Paint, Notepad và thành phần lõi".to_string(),
                description_en: "Removes unnecessary consumer, news, 3D, and utility apps on Windows 10 & 11. Strictly protects Microsoft Store, Winget, Camera, Calculator, Photos, Paint, Notepad, and core components".to_string(),
                safety_level: SafetyLevel::Recommended,
                default_enabled: true,
                target_type: "Appx".to_string(),
                technical_details: "Remove-AppxPackage & Remove-AppxProvisionedPackage (Hard Whitelist)".to_string(),
            },
            DebloatItem {
                id: "appx_cloud_content_block".to_string(),
                module_id: "module_appx".to_string(),
                os_target: "all".to_string(),
                name_vi: "Chặn tự động tải ứng dụng tài trợ ngầm".to_string(),
                name_en: "Block Auto-Install of Sponsored Apps".to_string(),
                description_vi: "Ngăn Windows tự động tải ứng dụng quảng cáo và trò chơi của bên thứ ba vào Start Menu sau mỗi bản cập nhật".to_string(),
                description_en: "Prevents Windows from automatically downloading sponsored partner apps into the Start Menu".to_string(),
                safety_level: SafetyLevel::Safe,
                default_enabled: true,
                target_type: "Registry".to_string(),
                technical_details: "CloudContent DisableWindowsConsumerFeatures=1 & ContentDeliveryManager".to_string(),
            },
        ],
    }
}
