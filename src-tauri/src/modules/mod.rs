pub mod ai;
pub mod appx;
pub mod background;
pub mod oem_apps;
pub mod system;
pub mod types;
pub mod ui;

use ai::get_ai_module;
use appx::get_appx_module;
use background::get_background_module;
use oem_apps::get_oem_apps_module;
use system::get_system_module;
pub use types::*;
use ui::get_ui_module;

pub fn get_all_modules() -> Vec<DebloatModule> {
    vec![
        get_appx_module(),
        get_oem_apps_module(),
        get_ai_module(),
        get_background_module(),
        get_system_module(),
        get_ui_module(),
    ]
}
