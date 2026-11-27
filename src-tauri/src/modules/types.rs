use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyLevel {
    Safe,
    Recommended,
    Optional,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebloatItem {
    pub id: String,
    pub module_id: String,
    pub os_target: String, // "all" | "win10" | "win11"
    pub name_vi: String,
    pub name_en: String,
    pub description_vi: String,
    pub description_en: String,
    pub safety_level: SafetyLevel,
    pub default_enabled: bool,
    pub target_type: String, // "Appx" | "Registry" | "Service" | "ScheduledTask" | "Command"
    pub technical_details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebloatModule {
    pub id: String,
    pub os_target: String, // "all" | "win10" | "win11"
    pub name_vi: String,
    pub name_en: String,
    pub description_vi: String,
    pub description_en: String,
    pub icon: String,
    pub items: Vec<DebloatItem>,
}

/// Kiểm tra nhãn tương thích `os_target` ("all" | "win10" | "win11") với `os_family` hiện tại.
pub fn is_os_target_compatible(os_target: &str, os_family: &str) -> bool {
    match os_target {
        "all" => true,
        "win10" => os_family == "win10",
        "win11" => os_family == "win11",
        _ => false,
    }
}
