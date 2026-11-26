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
    pub name_vi: String,
    pub name_en: String,
    pub description_vi: String,
    pub description_en: String,
    pub safety_level: SafetyLevel,
    pub default_enabled: bool,
    pub target_type: String, // "Appx" | "Registry" | "Service" | "ScheduledTask"
    pub technical_details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebloatModule {
    pub id: String,
    pub name_vi: String,
    pub name_en: String,
    pub description_vi: String,
    pub description_en: String,
    pub icon: String,
    pub items: Vec<DebloatItem>,
}
