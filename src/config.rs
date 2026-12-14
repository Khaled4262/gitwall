//! User settings, saved as `gitwall-settings.json` next to the exe so the folder is portable.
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

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path(), json);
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
