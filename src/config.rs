//! Configuration keys, defaults, and registration for `Options > Mods > Open WAILA > Config`.

use mod_api::{ClientHost, Registrar, SettingSpec};

pub const KEY_ENABLED: &str = "enabled";
pub const KEY_POSITION: &str = "position";
pub const KEY_SCALE: &str = "scale";
pub const KEY_OPACITY: &str = "opacity";
pub const KEY_SHIFT_FOR_DETAILS: &str = "shift_for_details";
pub const KEY_SHOW_MOD_NAME: &str = "show_mod_name";
pub const KEY_SHOW_HARVEST: &str = "show_harvest";
pub const KEY_SHOW_BLOCK_STATE: &str = "show_block_state";
pub const KEY_SHOW_CONTENTS: &str = "show_contents";
pub const KEY_SHOW_ENERGY: &str = "show_energy";
pub const KEY_SHOW_FLUIDS: &str = "show_fluids";
pub const KEY_SHOW_ENTITY_DETAILS: &str = "show_entity_details";
pub const KEY_SHOW_COORDS: &str = "show_coords";
pub const KEY_SHOW_REGISTRY_ID: &str = "show_registry_id";

pub const POSITION_OPTIONS: [&str; 3] = ["top_center", "top_left", "top_right"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudPosition {
    TopCenter,
    TopLeft,
    TopRight,
}

impl HudPosition {
    pub fn from_choice(index: u32) -> Self {
        match index {
            1 => Self::TopLeft,
            2 => Self::TopRight,
            _ => Self::TopCenter,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WailaConfig {
    pub enabled: bool,
    pub position: HudPosition,
    pub scale: f32,
    pub opacity: f32,
    pub shift_for_details: bool,
    pub show_mod_name: bool,
    pub show_harvest: bool,
    pub show_block_state: bool,
    pub show_contents: bool,
    pub show_energy: bool,
    pub show_fluids: bool,
    pub show_entity_details: bool,
    pub show_coords: bool,
    pub show_registry_id: bool,
}

impl Default for WailaConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            position: HudPosition::TopCenter,
            scale: 1.0,
            opacity: 0.88,
            shift_for_details: true,
            show_mod_name: true,
            show_harvest: true,
            show_block_state: true,
            show_contents: true,
            show_energy: true,
            show_fluids: true,
            show_entity_details: true,
            show_coords: false,
            show_registry_id: false,
        }
    }
}

/// Register all Open WAILA settings under `Options > Mods > Open WAILA > Config`.
pub fn register_settings(registrar: &mut dyn Registrar) {
    let specs = [
        SettingSpec::toggle(KEY_ENABLED, "Show Tooltip Overlay", true),
        SettingSpec::choice(
            KEY_POSITION,
            "Overlay Position",
            POSITION_OPTIONS,
            0,
        ),
        SettingSpec::range(KEY_SCALE, "Overlay Scale", 0.7, 1.5, 0.05, 1.0),
        SettingSpec::range(KEY_OPACITY, "Background Opacity", 0.25, 1.0, 0.05, 0.88),
        SettingSpec::toggle(KEY_SHIFT_FOR_DETAILS, "Shift for Extra Details", true),
        SettingSpec::toggle(KEY_SHOW_MOD_NAME, "Show Mod Name", true),
        SettingSpec::toggle(KEY_SHOW_HARVEST, "Show Harvest Tool & Tier", true),
        SettingSpec::toggle(KEY_SHOW_BLOCK_STATE, "Show Block State Details", true),
        SettingSpec::toggle(KEY_SHOW_CONTENTS, "Show Container Contents", true),
        SettingSpec::toggle(KEY_SHOW_ENERGY, "Show Energy Storage", true),
        SettingSpec::toggle(KEY_SHOW_FLUIDS, "Show Fluid Tanks", true),
        SettingSpec::toggle(KEY_SHOW_ENTITY_DETAILS, "Show Entity Details", true),
        SettingSpec::toggle(KEY_SHOW_COORDS, "Show Coordinates", false),
        SettingSpec::toggle(KEY_SHOW_REGISTRY_ID, "Show Registry ID", false),
    ];

    for spec in specs {
        let _ = registrar.register_setting(spec);
    }
}

/// Read the active configuration from the client host, falling back to defaults.
pub fn read_config(host: &dyn ClientHost) -> WailaConfig {
    let def = WailaConfig::default();
    WailaConfig {
        enabled: host.setting_bool(KEY_ENABLED).unwrap_or(def.enabled),
        position: host
            .setting_choice(KEY_POSITION)
            .map_or(def.position, HudPosition::from_choice),
        scale: host
            .setting_f64(KEY_SCALE)
            .map_or(def.scale, |v| (v as f32).clamp(0.7, 1.5)),
        opacity: host
            .setting_f64(KEY_OPACITY)
            .map_or(def.opacity, |v| (v as f32).clamp(0.25, 1.0)),
        shift_for_details: host
            .setting_bool(KEY_SHIFT_FOR_DETAILS)
            .unwrap_or(def.shift_for_details),
        show_mod_name: host
            .setting_bool(KEY_SHOW_MOD_NAME)
            .unwrap_or(def.show_mod_name),
        show_harvest: host
            .setting_bool(KEY_SHOW_HARVEST)
            .unwrap_or(def.show_harvest),
        show_block_state: host
            .setting_bool(KEY_SHOW_BLOCK_STATE)
            .unwrap_or(def.show_block_state),
        show_contents: host
            .setting_bool(KEY_SHOW_CONTENTS)
            .unwrap_or(def.show_contents),
        show_energy: host
            .setting_bool(KEY_SHOW_ENERGY)
            .unwrap_or(def.show_energy),
        show_fluids: host
            .setting_bool(KEY_SHOW_FLUIDS)
            .unwrap_or(def.show_fluids),
        show_entity_details: host
            .setting_bool(KEY_SHOW_ENTITY_DETAILS)
            .unwrap_or(def.show_entity_details),
        show_coords: host
            .setting_bool(KEY_SHOW_COORDS)
            .unwrap_or(def.show_coords),
        show_registry_id: host
            .setting_bool(KEY_SHOW_REGISTRY_ID)
            .unwrap_or(def.show_registry_id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let cfg = WailaConfig::default();
        assert!(cfg.enabled);
        assert_eq!(cfg.position, HudPosition::TopCenter);
        assert!(!cfg.show_registry_id);
        assert!(!cfg.show_coords);
        assert!(cfg.show_mod_name);
        assert!(cfg.shift_for_details);
    }

    #[test]
    fn position_choice_mapping() {
        assert_eq!(HudPosition::from_choice(0), HudPosition::TopCenter);
        assert_eq!(HudPosition::from_choice(1), HudPosition::TopLeft);
        assert_eq!(HudPosition::from_choice(2), HudPosition::TopRight);
        assert_eq!(HudPosition::from_choice(99), HudPosition::TopCenter);
    }
}
