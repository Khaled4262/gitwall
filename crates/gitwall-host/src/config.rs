//! User settings, saved as `gitwall-settings.json` next to the exe so the folder is portable.
use crate::consent::{Grant, Revoked};
use crate::data::REVOKED;
use crate::hash;
use crate::library::{Wallpaper, bundled, is_bundled, root};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Display device name -> wallpaper id; an empty id leaves the display without one.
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
    /// The control panel's colors: `auto` follows Windows, or `dark` or `light`.
    pub theme: String,
    /// Whether the first-run tour has been shown.
    pub tour_seen: bool,
    /// Wallpaper id -> the live data the user let it have (see `consent`).
    pub grants: HashMap<String, Grant>,
    /// `grants` as this Windows account saved them (see `seal`), so that a settings file from
    /// elsewhere can't allow a wallpaper anything.
    pub grants_seal: String,
    /// Why the saved settings couldn't be used, if they couldn't (see `load`).
    #[serde(skip)]
    pub unreadable: Option<String>,
    /// Wallpapers whose permissions changed since the settings were last saved.
    #[serde(skip)]
    pub unsaved: BTreeSet<String>,
    #[serde(skip)]
    pub revoked: Revoked,
    /// Where the settings are saved.
    #[serde(skip)]
    pub file: PathBuf,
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
            theme: "auto".into(),
            tour_seen: false,
            grants: HashMap::new(),
            grants_seal: String::new(),
            unreadable: None,
            unsaved: BTreeSet::new(),
            revoked: Revoked::default(),
            file: PathBuf::new(),
        }
    }
}

impl Config {
    /// The saved settings, with the permissions noted in gitwall's data folder `data` taken back.
    pub fn load(data: &Path) -> Config {
        Config::open(root().join("gitwall-settings.json"), Revoked(data.join(REVOKED)))
    }

    fn open(file: PathBuf, revoked: Revoked) -> Config {
        let mut cfg = Config { revoked, ..Config::load_from(&file) };
        cfg.file = file;
        let known: BTreeSet<String> = cfg.grants.keys().cloned().chain(bundled()).collect();
        for id in known.into_iter().filter(|id| cfg.revoked.has(id)) {
            // Kept, with nothing allowed: a built-in wallpaper without one is allowed what it asks for.
            let grant = cfg.grants.entry(id.clone()).or_default();
            *grant = Grant { files: std::mem::take(&mut grant.files), ..Grant::default() };
            cfg.unsaved.insert(id);
        }
        cfg
    }

    /// The settings saved at `path`, or the defaults. Settings that can't be read are moved aside
    /// to a `.bad` file, so that the next save doesn't write over what the user may want back.
    fn load_from(path: &Path) -> Config {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Config::default(),
            read => read.map_err(|e| e.to_string()),
        };
        text.and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())).map(Config::checked).unwrap_or_else(
            |e| {
                let bad = path.with_extension("json.bad");
                let kept = fs::rename(path, &bad).is_ok();
                let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let why = format!(
                    "{} couldn't be read ({e}), so gitwall started with its default settings{}",
                    name(path),
                    if kept { format!(" and kept the old file as {}", name(&bad)) } else { String::new() }
                );
                Config { unreadable: Some(why), ..Config::default() }
            },
        )
    }

    /// Forget what added wallpapers were allowed unless this account saved it. A built-in one only
    /// keeps what it had for the files this version wrote, and may hold the user's "no".
    fn checked(mut self) -> Config {
        if !hash::sealed(&self.grants_seal, &self.grants_text()) {
            self.grants.retain(|id, _| is_bundled(id));
        }
        self
    }

    /// The permissions in one fixed order.
    fn grants_text(&self) -> String {
        serde_json::to_value(&self.grants).unwrap_or_default().to_string()
    }

    /// Written to a temporary file first, so a crash mid-write never leaves a broken settings file.
    pub fn save(&mut self) -> Result<(), String> {
        self.grants_seal = hash::seal(&self.grants_text());
        let temp = self.file.with_extension("json.tmp");
        serde_json::to_string_pretty(self)
            .map_err(std::io::Error::from)
            .and_then(|json| fs::write(&temp, json))
            .and_then(|()| fs::rename(&temp, &self.file))
            .map_err(|e| format!("gitwall couldn't save its settings: {e}"))?;
        self.unsaved.clear();
        self.revoked.clear();
        Ok(())
    }

    /// Keep and save the user's decision for the wallpaper `id`. It counts from now on even if it
    /// can't be saved. It is noted first, so that what was saved before doesn't count at the next start.
    pub fn decide(&mut self, id: &str, grant: Grant) -> Result<(), String> {
        self.grants.insert(id.to_string(), grant);
        self.unsaved.insert(id.to_string());
        let noted = self.revoked.add(id);
        self.save().map_err(|e| {
            let next = if noted.is_ok() {
                "gitwall uses your choice until it quits, and then starts with this wallpaper's permissions off."
            } else {
                "gitwall uses your choice until it quits, but an earlier one may come back after that."
            };
            format!("{e}. {next} Check that the disk isn't full, then press Try again under Permissions.")
        })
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
        };
        let mut cfg = Config::default();
        cfg.props.insert("pond".into(), Map::from_iter([("fish".to_string(), Value::from(25))]));
        let values = cfg.values(&w);
        assert_eq!(values["fish"], 25);
        assert_eq!(values["night"], false);
        assert!(!values.contains_key("info"));
    }

    #[test]
    fn a_permission_taken_back_stays_off_when_saving_fails() {
        use crate::consent::{allowed, approve_bundled, online};
        use crate::library::{Feeds, shipped};
        let dir = std::env::temp_dir().join("gitwall-test-revoked");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let open = || Config::open(dir.join("gitwall-settings.json"), Revoked(dir.join("data").join(REVOKED)));
        let music = Feeds { music: true, ..Feeds::default() };
        let page = |id: &str| Wallpaper {
            id: id.into(),
            title: id.into(),
            kind: Kind::Web,
            url: String::new(),
            thumb: None,
            props: None,
            feeds: music,
        };
        let (mine, vinyl, files) = (page("mine"), page("vinyl"), shipped("vinyl").unwrap());
        let has = |cfg: &Config, w: &Wallpaper, files: &str| {
            let grant = cfg.grants.get(&w.id);
            (online(w, grant, files), allowed(w, grant, files) == music)
        };
        let all = |files: &str| Grant { files: files.into(), allowed: music, internet: true };
        let mut cfg = open();
        cfg.decide("mine", all("a")).unwrap();
        cfg.decide("vinyl", all(&files)).unwrap();
        assert_eq!((has(&open(), &mine, "a"), has(&open(), &vinyl, &files)), ((true, true), (true, true)));

        // A folder where the new settings would be written makes every save fail.
        let blocked = dir.join("gitwall-settings.json.tmp");
        fs::create_dir(&blocked).unwrap();
        for (id, files, key) in [("mine", "a", "internet"), ("vinyl", files.as_str(), "music")] {
            let mut grant = all(files);
            assert!(grant.switch(key, false));
            assert!(cfg.decide(id, grant).unwrap_err().contains("permissions off"));
        }
        assert_eq!((has(&cfg, &mine, "a"), has(&cfg, &vinyl, &files)), ((false, true), (true, false)), "at once");
        assert_eq!(cfg.unsaved.len(), 2);

        // Opened again, the saved settings still allow everything, but none of it counts.
        let mut again = open();
        approve_bundled(&mut again.grants, &[page("vinyl")], |_| files.clone());
        assert_eq!((has(&again, &mine, "a"), has(&again, &vinyl, &files)), ((false, false), (false, false)));
        assert_eq!(again.unsaved.len(), 2);
        assert!(again.save().is_err() && again.unsaved.len() == 2);

        // Once a save works the decision is in the settings, and what is allowed next stays.
        fs::remove_dir(&blocked).unwrap();
        cfg.save().unwrap();
        assert!(cfg.unsaved.is_empty() && open().unsaved.is_empty());
        assert_eq!((has(&open(), &mine, "a"), has(&open(), &vinyl, &files)), ((false, true), (true, false)));
        cfg.decide("mine", all("a")).unwrap();
        assert_eq!(has(&open(), &mine, "a"), (true, true));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unreadable_settings_are_kept_aside() {
        let dir = std::env::temp_dir().join("gitwall-test-settings");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("gitwall-settings.json");
        assert!(Config::load_from(&path).unreadable.is_none(), "having no settings yet is fine");
        fs::write(&path, r#"{ "fps": 60, "#).unwrap();
        let cfg = Config::load_from(&path);
        assert!(cfg.unreadable.unwrap().contains("kept the old file as gitwall-settings.json.bad"));
        assert_eq!(cfg.fps, Config::default().fps);
        assert_eq!(fs::read_to_string(dir.join("gitwall-settings.json.bad")).unwrap(), r#"{ "fps": 60, "#);
        assert!(!path.exists());
    }

    #[test]
    fn permissions_saved_elsewhere_are_forgotten() {
        let grants = r#""grants": {"mine": {"internet": true}, "vinyl": {}}"#;
        let load = |seal: &str| {
            let text = format!(r#"{{{grants}, "grants_seal": "{seal}"}}"#);
            serde_json::from_str::<Config>(&text).unwrap().checked()
        };
        let ours = hash::seal(&serde_json::from_str::<Config>(&format!("{{{grants}}}")).unwrap().grants_text());
        assert_eq!(load(&ours).grants.len(), 2);
        for forged in ["", "00", "not hex"] {
            assert_eq!(load(forged).grants.keys().collect::<Vec<_>>(), ["vinyl"], "{forged}");
        }
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let cfg: Config = serde_json::from_str(r#"{ "fps": 60 }"#).unwrap();
        assert_eq!(cfg.fps, 60);
        assert!(cfg.mouse && cfg.icons && cfg.pause_on_cover);
        assert_eq!(cfg.brightness, 1.0);
    }
}
