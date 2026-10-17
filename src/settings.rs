use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub engine: EngineSettings,
    pub pads: PadsSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EngineSettings {
    pub voice_limit: usize,
    pub default_choke_fade_ms: f32,
    pub sfz_path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PadsSettings {
    pub snare: SnarePad,
    pub kick: SingleZonePad,
    pub tom1: DualZonePad,
    pub tom2: DualZonePad,
    pub tom3: DualZonePad,
    pub crash1: CymbalPad,
    pub ride: RidePad,
    pub crash2_aux: CymbalPad,
    pub hihat: HiHatPad,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnarePad {
    pub head_note: u8,
    pub rim_note: u8,
    pub cross_stick_note: u8,
    #[serde(default = "default_curve")]
    pub velocity_curve: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SingleZonePad {
    pub head_note: u8,
    #[serde(default = "default_curve")]
    pub velocity_curve: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DualZonePad {
    pub head_note: u8,
    pub rim_note: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CymbalPad {
    pub bow_note: u8,
    pub edge_note: u8,
    pub choke_group: u32,
    pub choke_fade_ms: f32,
    pub listen_poly_aftertouch: bool,
    pub listen_channel_aftertouch: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RidePad {
    pub bow_note: u8,
    pub edge_note: u8,
    pub bell_note: u8,
    pub choke_group: u32,
    pub choke_fade_ms: f32,
    pub listen_poly_aftertouch: bool,
    pub listen_channel_aftertouch: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HiHatPad {
    pub pedal_cc: u8,
    pub bow_open_note: u8,
    pub bow_closed_note: u8,
    pub edge_open_note: u8,
    pub edge_closed_note: u8,
    pub foot_chick_note: u8,
    pub choke_group: u32,
    pub choke_fade_ms: f32,
    pub quarter_open_threshold: f32,
    pub half_open_threshold: f32,
    pub closed_threshold: f32,
}

fn default_curve() -> String {
    "linear".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine: EngineSettings {
                voice_limit: 64,
                default_choke_fade_ms: 12.0,
                sfz_path: "kits/default.sfz".to_string(),
            },
            pads: PadsSettings {
                snare: SnarePad {
                    head_note: 38,
                    rim_note: 40,
                    cross_stick_note: 37,
                    velocity_curve: "logarithmic".to_string(),
                },
                kick: SingleZonePad {
                    head_note: 36,
                    velocity_curve: "linear".to_string(),
                },
                tom1: DualZonePad { head_note: 48, rim_note: 50 },
                tom2: DualZonePad { head_note: 45, rim_note: 47 },
                tom3: DualZonePad { head_note: 43, rim_note: 58 },
                crash1: CymbalPad {
                    bow_note: 49,
                    edge_note: 55,
                    choke_group: 2,
                    choke_fade_ms: 12.0,
                    listen_poly_aftertouch: true,
                    listen_channel_aftertouch: true,
                },
                ride: RidePad {
                    bow_note: 51,
                    edge_note: 59,
                    bell_note: 53,
                    choke_group: 3,
                    choke_fade_ms: 15.0,
                    listen_poly_aftertouch: true,
                    listen_channel_aftertouch: true,
                },
                crash2_aux: CymbalPad {
                    bow_note: 57,
                    edge_note: 52,
                    choke_group: 4,
                    choke_fade_ms: 12.0,
                    listen_poly_aftertouch: true,
                    listen_channel_aftertouch: true,
                },
                hihat: HiHatPad {
                    pedal_cc: 4,
                    bow_open_note: 46,
                    bow_closed_note: 42,
                    edge_open_note: 26,
                    edge_closed_note: 22,
                    foot_chick_note: 44,
                    choke_group: 1,
                    choke_fade_ms: 10.0,
                    quarter_open_threshold: 0.30,
                    half_open_threshold: 0.60,
                    closed_threshold: 0.85,
                },
            },
        }
    }
}

impl Settings {
    pub fn load_or_default<P: AsRef<Path>>(path: P) -> Self {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(settings) = toml::from_str(&content) {
                return settings;
            }
        }
        Self::default()
    }
}
