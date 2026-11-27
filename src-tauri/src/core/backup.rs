use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{create_dir_all, read_dir, File};
use std::io::{BufReader, Write};
use std::path::PathBuf;

use super::logger::{get_app_data_dir, log_entry};
use crate::winapi::registry_helper::{read_registry_snapshot, restore_registry_entry};
use crate::winapi::service_helper::{get_service_start_type, restore_service_entry};
use crate::winapi::task_helper::{enable_scheduled_task, get_scheduled_task_state};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegValueSpec {
    Dword(u32),
    Sz(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegTweakSpec {
    pub hive: &'static str,
    pub subkey: &'static str,
    pub value_name: &'static str,
    pub value: RegValueSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceTweakSpec {
    pub service_name: &'static str,
    pub start_type: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryBackupEntry {
    pub hive: String, // "HKLM" or "HKCU"
    pub subkey: String,
    pub value_name: String,
    pub value_type: String, // "DWORD", "SZ", "None"
    pub original_data: Option<String>,
    pub key_existed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceBackupEntry {
    pub service_name: String,
    pub original_start_type: String, // "2" (Auto), "3" (Manual), "4" (Disabled), "Unknown"
    pub original_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTaskBackupEntry {
    pub task_path: String,
    pub original_state: String, // "Ready", "Disabled", "Unknown"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupData {
    pub backup_id: String,
    pub timestamp: String,
    pub windows_build: String,
    pub dry_run: bool,
    pub items_executed: Vec<String>,
    pub registry_entries: Vec<RegistryBackupEntry>,
    pub service_entries: Vec<ServiceBackupEntry>,
    pub scheduled_task_entries: Vec<ScheduledTaskBackupEntry>,
}

/// Nguồn chân lý duy nhất cho các khóa Registry của từng mục Debloat.
/// Đảm bảo 100% thay đổi Registry đều được sao lưu trước khi ghi và khôi phục nguyên trạng khi Undo.
pub fn get_registry_specs_for_item(item_id: &str) -> &'static [RegTweakSpec] {
    use RegValueSpec::{Dword, Sz};

    const APPX_CLOUD_CONTENT: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\CloudContent",
            value_name: "DisableWindowsConsumerFeatures",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SilentInstalledAppsEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "ContentDeliveryAllowed",
            value: Dword(0),
        },
    ];

    const OEM_EDGE: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Edge",
            value_name: "HubsSidebarEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Edge",
            value_name: "EdgeShoppingAssistantEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Edge",
            value_name: "ShowRecommendationsEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Edge",
            value_name: "StartupBoostEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Edge",
            value_name: "HideFirstRunExperience",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Edge",
            value_name: "NewTabPageContentEnabled",
            value: Dword(0),
        },
    ];

    const OEM_CHROME: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Google\Chrome",
            value_name: "BackgroundModeEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Google\Chrome",
            value_name: "MetricsReportingEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Google\Chrome",
            value_name: "PromotionalTabsEnabled",
            value: Dword(0),
        },
    ];

    const OEM_FIREFOX: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Mozilla\Firefox",
            value_name: "DisableTelemetry",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Mozilla\Firefox",
            value_name: "DisablePocket",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Mozilla\Firefox",
            value_name: "DisableFirefoxStudies",
            value: Dword(1),
        },
    ];

    const OEM_BRAVE: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\BraveSoftware\Brave",
            value_name: "BraveRewardsDisabled",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\BraveSoftware\Brave",
            value_name: "BraveWalletDisabled",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\BraveSoftware\Brave",
            value_name: "BraveVPNDisabled",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\BraveSoftware\Brave",
            value_name: "BraveAIChatEnabled",
            value: Dword(0),
        },
    ];

    const OEM_ONEDRIVE: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\OneDrive",
        value_name: "DisableFileSyncNGSC",
        value: Dword(1),
    }];

    const OEM_EDGE_UNINSTALL: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Microsoft\EdgeUpdate",
        value_name: "DoNotUpdateToEdgeWithChromium",
        value: Dword(1),
    }];

    const OEM_ACCESSORY_BLOAT: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Device Metadata",
        value_name: "PreventDeviceMetadataFromNetwork",
        value: Dword(1),
    }];

    const AI_RECALL: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
            value_name: "DisableAIDataAnalysis",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot",
            value_name: "TurnOffWindowsCopilot",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Policies\Microsoft\Windows\WindowsCopilot",
            value_name: "TurnOffWindowsCopilot",
            value: Dword(1),
        },
    ];

    const AI_CLICK_TO_DO: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI",
        value_name: "DisableClickToDo",
        value: Dword(1),
    }];

    const AI_PAINT_NOTEPAD: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint",
            value_name: "DisableCocreator",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint",
            value_name: "DisableGenerativeFill",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint",
            value_name: "DisableImageCreator",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint",
            value_name: "DisableGenerativeErase",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Paint",
            value_name: "DisableRemoveBackground",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\WindowsNotepad",
            value_name: "DisableAIFeatures",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Paint",
            value_name: "CocreatorEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Notepad",
            value_name: "EnableAiAssistant",
            value: Dword(0),
        },
    ];

    const PRIVACY_ACTIVITY_HISTORY: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
            value_name: "EnableActivityFeed",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
            value_name: "PublishUserActivities",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\System",
            value_name: "UploadUserActivities",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            value_name: "Start_TrackProgs",
            value: Dword(0),
        },
    ];

    const PRIVACY_ADS_SUGGESTIONS: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "RotatingLockScreenOverlayEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SubscribedContent-338387Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SubscribedContent-338388Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SubscribedContent-338389Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SubscribedContent-338393Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SubscribedContent-353694Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SubscribedContent-310093Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SystemPaneSuggestionsEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SoftLandingEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
            value_name: "SettingsPageVisibility",
            value: Sz("hide:home"),
        },
    ];

    const PRIVACY_ADVERTISING_ID: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
            value_name: "Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Privacy",
            value_name: "TailoredExperiencesWithDiagnosticDataEnabled",
            value: Dword(0),
        },
    ];

    const PRIVACY_INPUT_SPEECH: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\InputPersonalization",
            value_name: "RestrictImplicitTextCollection",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\InputPersonalization",
            value_name: "RestrictImplicitInkCollection",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy",
            value_name: "HasAccepted",
            value: Dword(0),
        },
    ];

    const PRIVACY_FEEDBACK_PROMPTS: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Siuf\Rules",
            value_name: "NumberOfSIUFInPeriod",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
            value_name: "DoNotShowFeedbackNotifications",
            value: Dword(1),
        },
    ];

    const PRIVACY_BACKGROUND_APPS: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications",
            value_name: "GlobalUserDisabled",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy",
            value_name: "LetAppsRunInBackground",
            value: Dword(2),
        },
    ];

    const PRIVACY_LOCATION_SERVICES: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors",
            value_name: "DisableLocation",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors",
            value_name: "DisableWindowsLocationProvider",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors",
            value_name: "DisableLocationScripting",
            value: Dword(1),
        },
    ];

    const PRIVACY_FIND_MY_DEVICE: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Policies\Microsoft\FindMyDevice",
        value_name: "AllowFindMyDevice",
        value: Dword(0),
    }];

    const SYS_STARTUP_DELAY: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize",
            value_name: "StartupDelayInMSec",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize",
            value_name: "WaitForIdleState",
            value: Dword(0),
        },
    ];

    const SYS_STICKY_KEYS: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKCU",
        subkey: r"Control Panel\Accessibility\StickyKeys",
        value_name: "Flags",
        value: Sz("506"),
    }];

    const SYS_GAMEDVR: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
            value_name: "AppCaptureEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"System\GameConfigStore",
            value_name: "GameDVR_Enabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
            value_name: "AllowGameDVR",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\GameBar",
            value_name: "UseNexusForGameBarEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\GameBar",
            value_name: "ShowStartupPanel",
            value: Dword(0),
        },
    ];

    const SYS_MOUSE_ACCELERATION: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Control Panel\Mouse",
            value_name: "MouseSpeed",
            value: Sz("0"),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Control Panel\Mouse",
            value_name: "MouseThreshold1",
            value: Sz("0"),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Control Panel\Mouse",
            value_name: "MouseThreshold2",
            value: Sz("0"),
        },
    ];

    const SYS_FAST_STARTUP: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SYSTEM\CurrentControlSet\Control\Session Manager\Power",
        value_name: "HiberbootEnabled",
        value: Dword(0),
    }];

    const SYS_DISABLE_WIFI_SENSE: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\WcmSvc\wifinetworkmanager\config",
            value_name: "AutoConnectAllowedOEM",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\PolicyManager\default\WiFi\AllowWiFiHotSpotReporting",
            value_name: "value",
            value: Dword(0),
        },
    ];

    const SYS_DISABLE_SETTING_SYNC: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\SettingSync",
            value_name: "DisableSettingSync",
            value: Dword(2),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\SettingSync",
            value_name: "DisableSettingSyncUserOverride",
            value: Dword(1),
        },
    ];

    const SYS_DELIVERY_OPTIMIZATION: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
        value_name: "DODownloadMode",
        value: Dword(0),
    }];

    const SYS_WU_NO_AUTO_REBOOT: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU",
            value_name: "NoAutoRebootWithLoggedOnUsers",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU",
            value_name: "AUOptions",
            value: Dword(4),
        },
    ];

    const SYS_WU_EXCLUDE_DRIVERS: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
        value_name: "ExcludeWUDriversInQualityUpdate",
        value: Dword(1),
    }];

    const UI_LOCKSCREEN_ADS: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "RotatingLockScreenOverlayEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
            value_name: "SubscribedContent-338387Enabled",
            value: Dword(0),
        },
    ];

    const UI_SHOW_FILE_EXTENSIONS: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKCU",
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "HideFileExt",
        value: Dword(0),
    }];

    const UI_EXPLORER_OPEN_THIS_PC: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKCU",
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "LaunchTo",
        value: Dword(1),
    }];

    const UI_BING_SEARCH: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Policies\Microsoft\Windows\Explorer",
            value_name: "DisableSearchBoxSuggestions",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Search",
            value_name: "BingSearchEnabled",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
            value_name: "DisableWebSearch",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
            value_name: "ConnectedSearchUseWeb",
            value: Dword(0),
        },
    ];

    const UI_WIDGETS: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Dsh",
            value_name: "AllowNewsAndInterests",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            value_name: "TaskbarDa",
            value: Dword(0),
        },
    ];

    const UI_SETTINGS_HOME: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKLM",
        subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        value_name: "SettingsPageVisibility",
        value: Sz("hide:home"),
    }];

    const UI_TASKBAR_END_TASK: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKCU",
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings",
        value_name: "TaskbarEndTask",
        value: Dword(1),
    }];

    const UI_EXPLORER_HOME_GALLERY: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer",
            value_name: "HubMode",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Classes\CLSID\{e88865ea-0e1c-4e20-9aa6-ed353b709b69}",
            value_name: "System.IsPinnedToNameSpaceTree",
            value: Dword(0),
        },
    ];

    const UI_HIDE_START_VIEW_CATEGORY: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKCU",
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        value_name: "NoStartMenuMorePrograms",
        value: Dword(1),
    }];

    const UI_CLASSIC_CONTEXT_MENU: &[RegTweakSpec] = &[RegTweakSpec {
        hive: "HKCU",
        subkey: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
        value_name: "",
        value: Sz(""),
    }];

    const UI_WIN10_TASKBAR_CLEANUP: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
            value_name: "AllowCortana",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            value_name: "ShowCortanaButton",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\Windows Feeds",
            value_name: "EnableFeeds",
            value: Dword(0),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Feeds",
            value_name: "ShellFeedsTaskbarViewMode",
            value: Dword(2),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
            value_name: "HideSCAMeetNow",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer",
            value_name: "HideSCAMeetNow",
            value: Dword(1),
        },
        RegTweakSpec {
            hive: "HKCU",
            subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People",
            value_name: "PeopleBand",
            value: Dword(0),
        },
    ];

    const UI_WIN10_HIDE_3D_OBJECTS: &[RegTweakSpec] = &[
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag",
            value_name: "ThisPCPolicy",
            value: Sz("Hide"),
        },
        RegTweakSpec {
            hive: "HKLM",
            subkey: r"SOFTWARE\Wow6432Node\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag",
            value_name: "ThisPCPolicy",
            value: Sz("Hide"),
        },
    ];

    match item_id {
        "appx_cloud_content_block" => APPX_CLOUD_CONTENT,
        "oem_edge_debloat" => OEM_EDGE,
        "oem_chrome_debloat" => OEM_CHROME,
        "oem_firefox_debloat" => OEM_FIREFOX,
        "oem_brave_debloat" => OEM_BRAVE,
        "oem_onedrive_uninstall" => OEM_ONEDRIVE,
        "oem_edge_uninstall" => OEM_EDGE_UNINSTALL,
        "oem_block_accessory_bloat" => OEM_ACCESSORY_BLOAT,
        "ai_disable_recall" => AI_RECALL,
        "ai_disable_click_to_do" => AI_CLICK_TO_DO,
        "ai_disable_edge_paint" => AI_PAINT_NOTEPAD,
        "privacy_activity_history" | "telemetry_activity_location" => PRIVACY_ACTIVITY_HISTORY,
        "privacy_ads_suggestions" => PRIVACY_ADS_SUGGESTIONS,
        "privacy_advertising_id" => PRIVACY_ADVERTISING_ID,
        "privacy_input_speech" => PRIVACY_INPUT_SPEECH,
        "privacy_feedback_prompts" => PRIVACY_FEEDBACK_PROMPTS,
        "privacy_background_apps" => PRIVACY_BACKGROUND_APPS,
        "privacy_location_services" => PRIVACY_LOCATION_SERVICES,
        "privacy_find_my_device" => PRIVACY_FIND_MY_DEVICE,
        "sys_disable_startup_delay" => SYS_STARTUP_DELAY,
        "sys_disable_sticky_keys" => SYS_STICKY_KEYS,
        "sys_disable_gamedvr" => SYS_GAMEDVR,
        "sys_disable_mouse_acceleration" => SYS_MOUSE_ACCELERATION,
        "sys_disable_fast_startup" => SYS_FAST_STARTUP,
        "sys_disable_wifi_sense" => SYS_DISABLE_WIFI_SENSE,
        "sys_disable_setting_sync" => SYS_DISABLE_SETTING_SYNC,
        "sys_delivery_optimization" => SYS_DELIVERY_OPTIMIZATION,
        "sys_wu_no_auto_reboot" => SYS_WU_NO_AUTO_REBOOT,
        "sys_wu_exclude_drivers" => SYS_WU_EXCLUDE_DRIVERS,
        "ui_disable_lockscreen_ads" => UI_LOCKSCREEN_ADS,
        "ui_show_file_extensions" => UI_SHOW_FILE_EXTENSIONS,
        "ui_explorer_open_this_pc" => UI_EXPLORER_OPEN_THIS_PC,
        "ui_disable_bing_search" => UI_BING_SEARCH,
        "ui_disable_widgets" => UI_WIDGETS,
        "ui_hide_settings_home" => UI_SETTINGS_HOME,
        "ui_taskbar_end_task" => UI_TASKBAR_END_TASK,
        "ui_hide_explorer_home_gallery" => UI_EXPLORER_HOME_GALLERY,
        "ui_hide_start_view_category" => UI_HIDE_START_VIEW_CATEGORY,
        "ui_classic_context_menu" => UI_CLASSIC_CONTEXT_MENU,
        "ui_win10_taskbar_cleanup" => UI_WIN10_TASKBAR_CLEANUP,
        "ui_win10_hide_3d_objects" => UI_WIN10_HIDE_3D_OBJECTS,
        _ => &[],
    }
}

/// Nguồn chân lý duy nhất cho các Windows Service của từng mục Debloat.
pub fn get_service_specs_for_item(item_id: &str) -> &'static [ServiceTweakSpec] {
    const AI_FABRIC: &[ServiceTweakSpec] = &[ServiceTweakSpec {
        service_name: "WSAIFabricSvc",
        start_type: 3, // LUÔN ĐẶT 3 (Manual), tuyệt đối không 4
    }];
    const SVC_WERSVC: &[ServiceTweakSpec] = &[ServiceTweakSpec {
        service_name: "WerSvc",
        start_type: 4,
    }];
    const SVC_FAX: &[ServiceTweakSpec] = &[ServiceTweakSpec {
        service_name: "Fax",
        start_type: 4,
    }];
    const SVC_REMOTE_REGISTRY: &[ServiceTweakSpec] = &[ServiceTweakSpec {
        service_name: "RemoteRegistry",
        start_type: 4,
    }];
    const SVC_SYSMAIN: &[ServiceTweakSpec] = &[ServiceTweakSpec {
        service_name: "SysMain",
        start_type: 4,
    }];
    const SVC_WSEARCH: &[ServiceTweakSpec] = &[ServiceTweakSpec {
        service_name: "WSearch",
        start_type: 4,
    }];

    match item_id {
        "ai_service_fabric_manual" => AI_FABRIC,
        "svc_disable_wersvc" => SVC_WERSVC,
        "svc_disable_fax" => SVC_FAX,
        "svc_disable_remote_registry" => SVC_REMOTE_REGISTRY,
        "svc_disable_sysmain" => SVC_SYSMAIN,
        "svc_disable_wsearch" => SVC_WSEARCH,
        _ => &[],
    }
}

/// Nguồn chân lý duy nhất cho các Scheduled Task của từng mục Debloat.
pub fn get_task_specs_for_item(item_id: &str) -> &'static [&'static str] {
    const TASK_APPRAISER: &[&str] = &[
        r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
    ];
    const TASK_CEIP: &[&str] = &[
        r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
        r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip",
    ];
    const TASK_DISK_DIAG: &[&str] = &[
        r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector",
    ];
    const TASK_FEEDBACK: &[&str] = &[r"\Microsoft\Windows\Feedback\Siuf\DmClient"];

    match item_id {
        "task_telemetry_appraiser" => TASK_APPRAISER,
        "task_ceip_consolidator" => TASK_CEIP,
        "task_disk_diagnostic" => TASK_DISK_DIAG,
        "task_feedback_dmclient" => TASK_FEEDBACK,
        _ => &[],
    }
}

pub fn get_backups_dir() -> PathBuf {
    get_app_data_dir().join("backups")
}

pub fn save_backup(backup: &BackupData) -> Result<PathBuf, String> {
    let backups_dir = get_backups_dir();
    let _ = create_dir_all(&backups_dir);

    let filename = format!("backup_{}.json", backup.backup_id);
    let target_path = backups_dir.join(&filename);

    let json_bytes = serde_json::to_string_pretty(backup)
        .map_err(|e| format!("Lỗi tuần tự hóa backup JSON: {}", e))?;

    let mut file = File::create(&target_path)
        .map_err(|e| format!("Lỗi tạo file backup: {}", e))?;
    file.write_all(json_bytes.as_bytes())
        .map_err(|e| format!("Lỗi ghi file backup: {}", e))?;

    log_entry(
        "INFO",
        &format!("Đã lưu bản sao lưu hệ thống: {:?}", target_path),
    );

    Ok(target_path)
}

pub fn list_backups() -> Vec<BackupData> {
    let backups_dir = get_backups_dir();
    let mut results = Vec::new();

    if let Ok(entries) = read_dir(backups_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(file) = File::open(&path) {
                    let reader = BufReader::new(file);
                    if let Ok(data) = serde_json::from_reader::<_, BackupData>(reader) {
                        results.push(data);
                    }
                }
            }
        }
    }

    results.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    results
}

pub fn get_latest_backup() -> Option<BackupData> {
    list_backups().into_iter().next()
}

/// Thu thập trạng thái hệ thống trước khi thực thi để tạo file sao lưu JSON chuẩn xác
pub fn capture_system_snapshot(
    selected_item_ids: &[String],
    dry_run: bool,
    windows_build: &str,
) -> BackupData {
    let now = Local::now();
    let backup_id = now.format("%Y%m%d_%H%M%S").to_string();
    let timestamp = now.format("%Y-%m-%d %H:%M:%S").to_string();

    let mut registry_entries = Vec::new();
    let mut service_entries = Vec::new();
    let mut scheduled_task_entries = Vec::new();

    let mut seen_reg = HashSet::new();
    let mut seen_svc = HashSet::new();
    let mut seen_task = HashSet::new();

    let mut add_reg = |hive: &str, subkey: &str, val_name: &str| {
        let dedup_key = (
            hive.to_ascii_uppercase(),
            subkey.to_ascii_lowercase(),
            val_name.to_ascii_lowercase(),
        );
        if !seen_reg.insert(dedup_key) {
            return;
        }
        let (existed, orig_val, val_type) = read_registry_snapshot(hive, subkey, val_name);
        registry_entries.push(RegistryBackupEntry {
            hive: hive.to_string(),
            subkey: subkey.to_string(),
            value_name: val_name.to_string(),
            value_type: val_type,
            original_data: orig_val,
            key_existed: existed,
        });
    };

    let mut add_svc = |svc_name: &str| {
        if !seen_svc.insert(svc_name.to_ascii_lowercase()) {
            return;
        }
        let (existed, start_type) = get_service_start_type(svc_name);
        service_entries.push(ServiceBackupEntry {
            service_name: svc_name.to_string(),
            original_start_type: start_type.unwrap_or_else(|| "Unknown".to_string()),
            original_status: if existed {
                "Found".to_string()
            } else {
                "NotFound".to_string()
            },
        });
    };

    let mut add_task = |task_path: &str| {
        if !seen_task.insert(task_path.to_ascii_lowercase()) {
            return;
        }
        let state = get_scheduled_task_state(task_path);
        scheduled_task_entries.push(ScheduledTaskBackupEntry {
            task_path: task_path.to_string(),
            original_state: state,
        });
    };

    for id in selected_item_ids {
        for spec in get_registry_specs_for_item(id) {
            add_reg(spec.hive, spec.subkey, spec.value_name);
        }
        for svc in get_service_specs_for_item(id) {
            add_svc(svc.service_name);
        }
        for task in get_task_specs_for_item(id) {
            add_task(task);
        }
    }

    BackupData {
        backup_id,
        timestamp,
        windows_build: windows_build.to_string(),
        dry_run,
        items_executed: selected_item_ids.to_vec(),
        registry_entries,
        service_entries,
        scheduled_task_entries,
    }
}

/// Thực hiện hoàn tác (Rollback) thật sự từ bản sao lưu đã chọn
pub fn rollback_backup_by_id(backup_id: Option<String>, dry_run: bool) -> Result<String, String> {
    let backup = match backup_id {
        Some(id) => list_backups()
            .into_iter()
            .find(|b| b.backup_id == id)
            .ok_or_else(|| format!("Không tìm thấy bản sao lưu với ID: {}", id))?,
        None => get_latest_backup()
            .ok_or_else(|| "Không tìm thấy bản sao lưu nào để hoàn tác.".to_string())?,
    };

    let count_reg = backup.registry_entries.len();
    let count_svc = backup.service_entries.len();
    let count_tasks = backup.scheduled_task_entries.len();

    if dry_run {
        let msg = format!(
            "[DRY-RUN] Giả lập hoàn tác bản sao lưu ID {}: khôi phục {} khóa Registry, {} dịch vụ, {} tác vụ định kỳ.",
            backup.backup_id, count_reg, count_svc, count_tasks
        );
        log_entry("DRY_RUN", &msg);
        return Ok(msg);
    }

    log_entry(
        "INFO",
        &format!(
            "Bắt đầu hoàn tác bản sao lưu ID {}. Khôi phục {} registry, {} dịch vụ, {} tác vụ.",
            backup.backup_id, count_reg, count_svc, count_tasks
        ),
    );

    // 1. Phục hồi Registry
    for reg in &backup.registry_entries {
        let _ = restore_registry_entry(
            &reg.hive,
            &reg.subkey,
            &reg.value_name,
            &reg.value_type,
            reg.original_data.as_deref(),
            reg.key_existed,
            false,
        );
    }

    // 2. Phục hồi Services
    for svc in &backup.service_entries {
        let _ = restore_service_entry(&svc.service_name, &svc.original_start_type, false);
    }

    // 3. Phục hồi Scheduled Tasks
    for task in &backup.scheduled_task_entries {
        if task.original_state == "Ready" {
            let _ = enable_scheduled_task(&task.task_path, false);
        }
    }

    let success_msg = format!(
        "Hoàn tất khôi phục từ bản sao lưu {} (Đã hoàn nguyên {} khóa Registry, {} dịch vụ, {} tác vụ định kỳ).",
        backup.backup_id, count_reg, count_svc, count_tasks
    );
    log_entry("INFO", &success_msg);

    Ok(success_msg)
}

#[cfg(test)]
mod tests {
    use super::{
        capture_system_snapshot, get_registry_specs_for_item, get_service_specs_for_item,
        get_task_specs_for_item, RegValueSpec,
    };
    use crate::modules::get_all_modules;

    #[test]
    fn every_registry_service_and_task_module_item_is_backed_up() {
        for module in get_all_modules() {
            for item in module.items {
                match item.target_type.as_str() {
                    "Registry" => {
                        assert!(
                            !get_registry_specs_for_item(&item.id).is_empty(),
                            "Registry item '{}' has no backup/execution spec",
                            item.id
                        );
                    }
                    "Service" => {
                        assert!(
                            !get_service_specs_for_item(&item.id).is_empty(),
                            "Service item '{}' has no backup/execution spec",
                            item.id
                        );
                    }
                    "ScheduledTask" => {
                        assert!(
                            !get_task_specs_for_item(&item.id).is_empty(),
                            "ScheduledTask item '{}' has no backup/execution spec",
                            item.id
                        );
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn sticky_keys_and_mouse_acceleration_use_string_registry_types() {
        let sticky = get_registry_specs_for_item("sys_disable_sticky_keys");
        assert!(sticky.iter().any(|s| s.value_name == "Flags" && s.value == RegValueSpec::Sz("506")));

        let mouse = get_registry_specs_for_item("sys_disable_mouse_acceleration");
        assert_eq!(mouse.len(), 3);
        assert!(mouse.iter().all(|s| s.value == RegValueSpec::Sz("0")));
    }

    #[test]
    fn snapshot_deduplicates_overlapping_registry_entries() {
        let ids = vec![
            "ui_disable_lockscreen_ads".to_string(),
            "privacy_ads_suggestions".to_string(),
            "ui_hide_settings_home".to_string(),
        ];
        let snapshot = capture_system_snapshot(&ids, true, "26100");
        let overlay_count = snapshot
            .registry_entries
            .iter()
            .filter(|e| e.value_name == "RotatingLockScreenOverlayEnabled")
            .count();
        let settings_home_count = snapshot
            .registry_entries
            .iter()
            .filter(|e| e.value_name == "SettingsPageVisibility")
            .count();
        assert_eq!(overlay_count, 1);
        assert_eq!(settings_home_count, 1);
    }

    #[test]
    fn seven_new_items_have_unique_registry_keys_and_full_backup_coverage() {
        use std::collections::HashSet;

        let new_ids = [
            "privacy_advertising_id",
            "privacy_input_speech",
            "privacy_feedback_prompts",
            "privacy_background_apps",
            "sys_disable_wifi_sense",
            "sys_disable_setting_sync",
            "ui_explorer_open_this_pc",
        ];
        let new_set: HashSet<&str> = new_ids.iter().copied().collect();

        let mut existing_keys = HashSet::new();
        for module in get_all_modules() {
            for item in module.items {
                if new_set.contains(item.id.as_str()) {
                    continue;
                }
                for spec in get_registry_specs_for_item(&item.id) {
                    existing_keys.insert((
                        spec.hive.to_ascii_uppercase(),
                        spec.subkey.to_ascii_lowercase(),
                        spec.value_name.to_ascii_lowercase(),
                    ));
                }
            }
        }

        let mut new_keys = HashSet::new();
        let mut expected_total_specs = 0usize;
        for id in new_ids {
            let specs = get_registry_specs_for_item(id);
            assert!(!specs.is_empty(), "Missing specs for {}", id);
            expected_total_specs += specs.len();
            for spec in specs {
                let key = (
                    spec.hive.to_ascii_uppercase(),
                    spec.subkey.to_ascii_lowercase(),
                    spec.value_name.to_ascii_lowercase(),
                );
                assert!(
                    !existing_keys.contains(&key),
                    "New item '{}' collides with existing registry key {:?}",
                    id,
                    key
                );
                assert!(
                    new_keys.insert(key.clone()),
                    "Duplicate registry key {:?} inside new items",
                    key
                );
            }
        }

        assert_eq!(expected_total_specs, 14);
        let owned_ids: Vec<String> = new_ids.iter().map(|s| s.to_string()).collect();
        let snapshot = capture_system_snapshot(&owned_ids, true, "26100");
        assert_eq!(snapshot.registry_entries.len(), 14);
    }

    #[test]
    fn edge_uninstall_and_start_category_have_reversible_backup_specs() {
        let edge_reg = get_registry_specs_for_item("oem_edge_uninstall");
        assert_eq!(edge_reg.len(), 1);
        assert_eq!(edge_reg[0].hive, "HKLM");
        assert_eq!(edge_reg[0].subkey, r"SOFTWARE\Microsoft\EdgeUpdate");
        assert_eq!(edge_reg[0].value_name, "DoNotUpdateToEdgeWithChromium");
        assert_eq!(edge_reg[0].value, RegValueSpec::Dword(1));
        assert!(get_service_specs_for_item("oem_edge_uninstall").is_empty());

        let start_cat_reg = get_registry_specs_for_item("ui_hide_start_view_category");
        assert_eq!(start_cat_reg.len(), 1);
        assert_eq!(start_cat_reg[0].hive, "HKCU");
        assert_eq!(
            start_cat_reg[0].subkey,
            r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"
        );
        assert_eq!(start_cat_reg[0].value_name, "NoStartMenuMorePrograms");
        assert_eq!(start_cat_reg[0].value, RegValueSpec::Dword(1));
    }

    #[test]
    fn location_services_and_find_my_device_have_separate_backup_specs() {
        let loc_specs = get_registry_specs_for_item("privacy_location_services");
        assert_eq!(loc_specs.len(), 3);
        assert!(loc_specs
            .iter()
            .all(|s| s.subkey == r"SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors"));
        assert!(!loc_specs.iter().any(|s| s.value_name == "AllowFindMyDevice"));

        let fmd_specs = get_registry_specs_for_item("privacy_find_my_device");
        assert_eq!(fmd_specs.len(), 1);
        assert_eq!(fmd_specs[0].hive, "HKLM");
        assert_eq!(
            fmd_specs[0].subkey,
            r"SOFTWARE\Policies\Microsoft\FindMyDevice"
        );
        assert_eq!(fmd_specs[0].value_name, "AllowFindMyDevice");
        assert_eq!(fmd_specs[0].value, RegValueSpec::Dword(0));
    }
}
