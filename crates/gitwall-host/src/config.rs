//! User settings, saved as `gitwall-settings.json` next to the exe so the folder is portable.
use crate::consent::Grant;
use crate::library::{Wallpaper, root};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::HashMap, fs, path::PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Display device name -> wallpaper id.
    pub displays: HashMap<String, String>,
    /// Wallpaper id -> its customised settings.
    pub props: HashMap<String, Map<String, Value>>,
    pub paused: bool,
    pub pause_on_cover: bool,
    pub pause_on_battery: bool,
    /// Frame-rate cap for all wallpapers; 0 means no cap.
    pub fps: u32,
    /// 0.1 (dim) to 1.0 (full).
    pub brightness: f64,
    pub icons: bool,
    pub clock: bool,
    pub calendar: bool,
    /// Pass mouse moves and clicks on the desktop through to the wallpaper.
    pub mouse: bool,
    /// Minutes between changing each display to the next wallpaper; 0 keeps the same one.
    pub rotate: u32,
    /// Wallpaper id -> the live data the user let it have (see `consent`).
    pub grants: HashMap<String, Grant>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            displays: HashMap::new(),
            props: HashMap::new(),
            paused: false,
            pause_on_cover: true,
            pause_on_battery: true,
            fps: 30,
            brightness: 1.0,
            icons: true,
            clock: false,
            calendar: false,
            mouse: true,
            rotate: 0,
            grants: HashMap::new(),
        }
    }
}

fn path() -> PathBuf {
    root().join("gitwall-settings.json")
}

impl Config {
    pub fn load() -> Config {
        fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// Written to a temporary file first, so a crash mid-write never leaves a broken settings file.
    pub fn save(&self) {
        let temp = path().with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self)
            && fs::write(&temp, json).is_ok()
        {
            let _ = fs::rename(temp, path());
        }
    }

    /// Settings to send to a wallpaper: its defaults, overridden by the user's changes.
    pub fn values(&self, w: &Wallpaper) -> Map<String, Value> {
        let mut out: Map<String, Value> = w
            .props
            .as_ref()
            .and_then(Value::as_object)
            .map(|p| p.iter().filter_map(|(k, v)| Some((k.clone(), v.get("value")?.clone()))).collect())
            .unwrap_or_default();
        if let Some(saved) = self.props.get(&w.id) {
            out.extend(saved.clone());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Kind;

    #[test]
    fn saved_settings_override_wallpaper_defaults() {
        let w = Wallpaper {
            id: "pond".into(),
            title: "Pond".into(),
            kind: Kind::Web,
            url: String::new(),
            thumb: None,
            props: Some(serde_json::json!({
                "fish": { "type": "slider", "value": 10 },
                "night": { "type": "checkbox", "value": false },
                "info": { "type": "label" }
            })),
            feeds: Default::default(),
            files: String::new(),
        };
        let mut cfg = Config::default();
        cfg.props.insert("pond".into(), Map::from_iter([("fish".to_string(), Value::from(25))]));
        let values = cfg.values(&w);
        assert_eq!(values["fish"], 25);
        assert_eq!(values["night"], false);
        assert!(!values.contains_key("info"));
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let cfg: Config = serde_json::from_str(r#"{ "fps": 60 }"#).unwrap();
        assert_eq!(cfg.fps, 60);
        assert!(cfg.mouse && cfg.icons && cfg.pause_on_cover);
        assert_eq!(cfg.brightness, 1.0);
    }
}
