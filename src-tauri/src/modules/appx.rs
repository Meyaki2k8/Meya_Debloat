use super::types::{DebloatItem, DebloatModule, SafetyLevel};

pub fn get_appx_module() -> DebloatModule {
    DebloatModule {
        id: "module_appx".to_string(),
        os_target: "all".to_string(),
        name_vi: "Dọn dẹp ứng dụng Windows".to_string(),
        name_en: "Windows Apps Debloat".to_string(),
        description_vi: "Gỡ bỏ các ứng dụng cài sẵn không cần thiết và ngăn tự động tải lại ứng dụng quảng cáo".to_string(),
        description_en: "Remove unwanted pre-installed apps and prevent sponsored apps from reinstalling".to_string(),
        icon: "Package".to_string(),
        items: vec![
            DebloatItem {
                id: "appx_consumer_junk".to_string(),
                module_id: "module_appx".to_string(),
                os_target: "all".to_string(),
                name_vi: "Gỡ các ứng dụng cài sẵn không cần thiết".to_string(),
                name_en: "Remove Unnecessary Pre-Installed Apps".to_string(),
                description_vi: "Gỡ nhóm ứng dụng giải trí, tin tức và tiện ích thừa trên Windows 10 & 11 trong khi vẫn giữ nguyên các thành phần lõi".to_string(),
                description_en: "Remove unnecessary entertainment, news, and utility apps on Windows 10 & 11 while preserving core system components".to_string(),
                safety_level: SafetyLevel::Recommended,
                default_enabled: true,
                target_type: "Appx".to_string(),
                technical_details: "Remove-AppxPackage & Remove-AppxProvisionedPackage (Hard Whitelist)".to_string(),
            },
            DebloatItem {
                id: "appx_cloud_content_block".to_string(),
                module_id: "module_appx".to_string(),
                os_target: "all".to_string(),
                name_vi: "Chặn tự động tải ứng dụng tài trợ".to_string(),
                name_en: "Block Auto-Install of Sponsored Apps".to_string(),
                description_vi: "Ngăn Windows tự động tải và cài đặt các ứng dụng, trò chơi quảng cáo của bên thứ ba".to_string(),
                description_en: "Prevent Windows from automatically downloading and installing third-party sponsored apps".to_string(),
                safety_level: SafetyLevel::Safe,
                default_enabled: true,
                target_type: "Registry".to_string(),
                technical_details: "CloudContent DisableWindowsConsumerFeatures=1 & ContentDeliveryManager".to_string(),
            },
        ],
    }
}
