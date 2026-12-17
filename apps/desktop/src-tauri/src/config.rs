use crate::error::ErrorCode;
use crate::platform::{ClickButton, MouseButton, Trigger};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CPS_MIN: f64 = 1.0;
pub const CPS_MAX: f64 = 22.0;
pub const CPS_STEP: f64 = 0.1;
pub const CPS_DEFAULT: f64 = 14.0;
/// fabi.ac-Regel: Autoclicker sind bis 14 CPS ausdrücklich erlaubt.
pub const RULE_CPS_LIMIT: f64 = 14.0;
pub const HOLD_MS_MIN: u32 = 1;
pub const HOLD_MS_MAX: u32 = 100;
pub const HOLD_MS_DEFAULT: u32 = 25;
/// Die Taste bleibt höchstens diesen Anteil des Intervalls gedrückt.
pub const HOLD_MAX_FRACTION: f64 = 0.5;
pub const RANDOMIZER_MAX: f64 = 0.25;
pub const RANDOMIZER_DEFAULT: f64 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    System,
    De,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub trigger: Trigger,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub cps: f64,
    pub mode: Mode,
    pub click_button: ClickButton,
    pub hold_ms: u32,
    pub randomizer_enabled: bool,
    pub randomizer_strength: f64,
    pub hotkey: Option<Hotkey>,
    pub focus_check_enabled: bool,
    pub language: Language,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cps: CPS_DEFAULT,
            mode: Mode::Hold,
            click_button: ClickButton::Left,
            hold_ms: HOLD_MS_DEFAULT,
            randomizer_enabled: false,
            randomizer_strength: RANDOMIZER_DEFAULT,
            hotkey: None,
            focus_check_enabled: false,
            language: Language::System,
        }
    }
}

/// Teil-Update aus der UI. Der Hotkey wird nur über die Aufnahme gesetzt.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigPatch {
    pub cps: Option<f64>,
    pub mode: Option<Mode>,
    pub click_button: Option<ClickButton>,
    pub hold_ms: Option<u32>,
    pub randomizer_enabled: Option<bool>,
    pub randomizer_strength: Option<f64>,
    pub clear_hotkey: bool,
    pub focus_check_enabled: Option<bool>,
    pub language: Option<Language>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Limits {
    pub cps_min: f64,
    pub cps_max: f64,
    pub cps_step: f64,
    pub rule_cps_limit: f64,
    pub hold_ms_min: u32,
    pub hold_ms_max: u32,
    pub randomizer_max: f64,
}

pub const LIMITS: Limits = Limits {
    cps_min: CPS_MIN,
    cps_max: CPS_MAX,
    cps_step: CPS_STEP,
    rule_cps_limit: RULE_CPS_LIMIT,
    hold_ms_min: HOLD_MS_MIN,
    hold_ms_max: HOLD_MS_MAX,
    randomizer_max: RANDOMIZER_MAX,
};

/// Die linke Maustaste ist als Toggle-Hotkey gesperrt, sonst wäre die App nicht mehr bedienbar.
pub fn hotkey_allowed(mode: Mode, trigger: Trigger) -> bool {
    !(mode == Mode::Toggle && trigger == Trigger::Mouse(MouseButton::Left))
}

fn round_cps(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

impl Config {
    pub fn validate(&self) -> Result<(), ErrorCode> {
        if !self.cps.is_finite() || self.cps < CPS_MIN || self.cps > CPS_MAX {
            return Err(ErrorCode::InvalidValue);
        }
        if self.hold_ms < HOLD_MS_MIN || self.hold_ms > HOLD_MS_MAX {
            return Err(ErrorCode::InvalidValue);
        }
        if !self.randomizer_strength.is_finite()
            || self.randomizer_strength < 0.0
            || self.randomizer_strength > RANDOMIZER_MAX
        {
            return Err(ErrorCode::InvalidValue);
        }
        if let Some(hotkey) = &self.hotkey {
            if !hotkey_allowed(self.mode, hotkey.trigger) {
                return Err(ErrorCode::HotkeyNotAllowed);
            }
        }
        Ok(())
    }

    /// Liefert die geänderte Konfiguration oder einen Fehler. `self` bleibt unverändert.
    pub fn with_patch(&self, patch: &ConfigPatch) -> Result<Config, ErrorCode> {
        let mut next = self.clone();
        if let Some(cps) = patch.cps {
            // Erst runden, dann den Bereich prüfen: Aufsummierte 0,1-Schritte liegen
            // um Float-Reste neben dem Rasterwert.
            if !cps.is_finite() {
                return Err(ErrorCode::InvalidValue);
            }
            next.cps = round_cps(cps);
        }
        if let Some(mode) = patch.mode {
            next.mode = mode;
        }
        if let Some(button) = patch.click_button {
            next.click_button = button;
        }
        if let Some(hold_ms) = patch.hold_ms {
            next.hold_ms = hold_ms;
        }
        if let Some(enabled) = patch.randomizer_enabled {
            next.randomizer_enabled = enabled;
        }
        if let Some(strength) = patch.randomizer_strength {
            next.randomizer_strength = strength;
        }
        if patch.clear_hotkey {
            next.hotkey = None;
        }
        if let Some(enabled) = patch.focus_check_enabled {
            next.focus_check_enabled = enabled;
        }
        if let Some(language) = patch.language {
            next.language = language;
        }
        next.validate()?;
        Ok(next)
    }

    pub fn over_rule_limit(&self) -> bool {
        self.cps > RULE_CPS_LIMIT
    }
}

/// Lädt die Einstellungen. Fehlt die Datei, gelten die Defaults ohne Fehler.
/// Ist sie unlesbar oder enthält sie unzulässige Werte, gelten die Defaults mit Fehler.
pub fn load(path: &Path) -> (Config, Option<ErrorCode>) {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Config::default(), None)
        }
        Err(_) => return (Config::default(), Some(ErrorCode::SettingsUnreadable)),
    };
    match serde_json::from_str::<Config>(&text) {
        Ok(config) if config.validate().is_ok() => (config, None),
        _ => (Config::default(), Some(ErrorCode::SettingsUnreadable)),
    }
}

/// Schreibt erst in eine temporäre Datei und benennt sie dann um.
pub fn save(path: &Path, config: &Config) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(config).map_err(std::io::Error::other)?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::MouseButton;
    use std::path::PathBuf;

    fn temp_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fabi-clicker-test-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("nested").join("settings.json")
    }

    #[test]
    fn defaults_match_spec() {
        let c = Config::default();
        assert_eq!(c.cps, 14.0);
        assert_eq!(c.mode, Mode::Hold);
        assert_eq!(c.click_button, ClickButton::Left);
        assert_eq!(c.hold_ms, 25);
        assert!(!c.randomizer_enabled);
        assert_eq!(c.randomizer_strength, 0.10);
        assert_eq!(c.hotkey, None);
        assert!(!c.focus_check_enabled);
        assert_eq!(c.language, Language::System);
        assert_eq!(c.validate(), Ok(()));
        assert!(!c.over_rule_limit());
    }

    #[test]
    fn limits_match_spec() {
        assert_eq!(LIMITS.cps_min, 1.0);
        assert_eq!(LIMITS.cps_max, 22.0);
        assert_eq!(LIMITS.cps_step, 0.1);
        assert_eq!(LIMITS.rule_cps_limit, 14.0);
        assert_eq!(LIMITS.hold_ms_min, 1);
        assert_eq!(LIMITS.hold_ms_max, 100);
        assert_eq!(LIMITS.randomizer_max, 0.25);
    }

    #[test]
    fn patch_accepts_range_edges_and_rounds_cps() {
        let c = Config::default();
        let lo = c.with_patch(&ConfigPatch {
            cps: Some(1.0),
            ..Default::default()
        });
        assert_eq!(lo.map(|c| c.cps), Ok(1.0));
        let hi = c.with_patch(&ConfigPatch {
            cps: Some(22.0),
            ..Default::default()
        });
        assert_eq!(hi.map(|c| c.cps), Ok(22.0));
        let rounded = c.with_patch(&ConfigPatch {
            cps: Some(13.44),
            ..Default::default()
        });
        assert_eq!(rounded.map(|c| c.cps), Ok(13.4));
    }

    #[test]
    fn patch_rejects_invalid_numbers_and_keeps_config() {
        let c = Config::default();
        for bad in [
            0.9,
            22.1,
            0.0,
            -3.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            let r = c.with_patch(&ConfigPatch {
                cps: Some(bad),
                ..Default::default()
            });
            assert_eq!(r, Err(ErrorCode::InvalidValue), "cps {bad}");
        }
        for bad in [-0.01, 0.26, f64::NAN, f64::INFINITY] {
            let r = c.with_patch(&ConfigPatch {
                randomizer_strength: Some(bad),
                ..Default::default()
            });
            assert_eq!(r, Err(ErrorCode::InvalidValue), "strength {bad}");
        }
        for bad in [0, 101, u32::MAX] {
            let r = c.with_patch(&ConfigPatch {
                hold_ms: Some(bad),
                ..Default::default()
            });
            assert_eq!(r, Err(ErrorCode::InvalidValue), "hold_ms {bad}");
        }
        assert_eq!(c, Config::default());
    }

    #[test]
    fn over_rule_limit_starts_above_fourteen() {
        let c = Config::default();
        let at = c
            .with_patch(&ConfigPatch {
                cps: Some(14.0),
                ..Default::default()
            })
            .unwrap();
        assert!(!at.over_rule_limit());
        let above = c
            .with_patch(&ConfigPatch {
                cps: Some(14.1),
                ..Default::default()
            })
            .unwrap();
        assert!(above.over_rule_limit());
    }

    #[test]
    fn left_mouse_is_no_toggle_hotkey() {
        let left = Trigger::Mouse(MouseButton::Left);
        assert!(hotkey_allowed(Mode::Hold, left));
        assert!(!hotkey_allowed(Mode::Toggle, left));
        assert!(hotkey_allowed(
            Mode::Toggle,
            Trigger::Mouse(MouseButton::X1)
        ));
        assert!(hotkey_allowed(Mode::Toggle, Trigger::Key(70)));

        let c = Config {
            hotkey: Some(Hotkey {
                trigger: left,
                label: "Maus links".into(),
            }),
            ..Config::default()
        };
        assert_eq!(c.validate(), Ok(()));
        let r = c.with_patch(&ConfigPatch {
            mode: Some(Mode::Toggle),
            ..Default::default()
        });
        assert_eq!(r, Err(ErrorCode::HotkeyNotAllowed));
    }

    #[test]
    fn clear_hotkey_removes_it() {
        let c = Config {
            hotkey: Some(Hotkey {
                trigger: Trigger::Key(70),
                label: "F".into(),
            }),
            ..Config::default()
        };
        let cleared = c
            .with_patch(&ConfigPatch {
                clear_hotkey: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(cleared.hotkey, None);
    }

    #[test]
    fn patch_json_rejects_unknown_fields() {
        let ok: Result<ConfigPatch, _> = serde_json::from_str(r#"{"cps": 12.5}"#);
        assert_eq!(ok.unwrap().cps, Some(12.5));
        let bad: Result<ConfigPatch, _> = serde_json::from_str(r#"{"cps": 12.5, "admin": true}"#);
        assert!(bad.is_err());
    }

    #[test]
    fn save_creates_parent_dir_and_roundtrips() {
        let path = temp_file("roundtrip");
        let c = Config {
            cps: 9.5,
            mode: Mode::Toggle,
            hotkey: Some(Hotkey {
                trigger: Trigger::Mouse(MouseButton::X2),
                label: "Maus 5".into(),
            }),
            ..Config::default()
        };
        save(&path, &c).unwrap();
        assert_eq!(load(&path), (c, None));
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn load_without_file_gives_defaults_without_error() {
        let path = temp_file("missing");
        assert_eq!(load(&path), (Config::default(), None));
    }

    #[test]
    fn load_of_broken_file_gives_defaults_with_error() {
        let path = temp_file("broken");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(
            load(&path),
            (Config::default(), Some(ErrorCode::SettingsUnreadable))
        );
    }

    #[test]
    fn load_rejects_out_of_range_values() {
        let path = temp_file("range");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"cps": 500.0}"#).unwrap();
        assert_eq!(
            load(&path),
            (Config::default(), Some(ErrorCode::SettingsUnreadable))
        );
        std::fs::write(
            &path,
            r#"{"mode": "Toggle", "hotkey": {"trigger": {"Mouse": "Left"}, "label": "x"}}"#,
        )
        .unwrap();
        assert_eq!(
            load(&path),
            (Config::default(), Some(ErrorCode::SettingsUnreadable))
        );
    }

    #[test]
    fn load_fills_missing_and_ignores_unknown() {
        let path = temp_file("partial");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"cps": 8.0, "future_field": [1, 2, 3]}"#).unwrap();
        let (c, err) = load(&path);
        assert_eq!(err, None);
        assert_eq!(c.cps, 8.0);
        assert_eq!(c.hold_ms, 25);
        assert_eq!(c.mode, Mode::Hold);
    }
}

#[cfg(test)]
mod rounding_tests {
    use super::*;

    fn patched(cps: f64) -> Result<f64, ErrorCode> {
        Config::default()
            .with_patch(&ConfigPatch {
                cps: Some(cps),
                ..Default::default()
            })
            .map(|c| c.cps)
    }

    #[test]
    fn cps_is_rounded_before_the_range_check() {
        // Die UI addiert 0,1-Schritte: 14,0 + 80 × 0,1 ergibt etwas mehr als 22,0.
        let summed = (0..80).fold(14.0_f64, |acc, _| acc + 0.1);
        assert!(summed > 22.0);
        assert_eq!(patched(summed), Ok(22.0));
        assert_eq!(patched(22.04), Ok(22.0));
        assert_eq!(patched(0.96), Ok(1.0));
        assert_eq!(patched(22.05), Err(ErrorCode::InvalidValue));
        assert_eq!(patched(0.94), Err(ErrorCode::InvalidValue));
        assert_eq!(patched(f64::NAN), Err(ErrorCode::InvalidValue));
        assert_eq!(patched(f64::INFINITY), Err(ErrorCode::InvalidValue));
    }
}
