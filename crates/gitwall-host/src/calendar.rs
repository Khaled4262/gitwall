//! Events for the calendar shown on the wallpaper.
//!
//! Each source implements [`Source`]. `LocalFile` reads `calendar.json` next to the exe:
//!   { "events": [ { "title": "Dentist", "start": "2026-12-11T15:00", "end": "2026-12-11T16:00", "allDay": false } ] }
//! A Google Calendar source can be added the same way.
use serde_json::Value;

pub trait Source {
    /// Upcoming events as JSON objects with `title`, `start`, `end` (ISO 8601) and `allDay`.
    fn events(&self) -> Vec<Value>;
}

/// Reads `calendar.json` in the app folder.
pub struct LocalFile;

impl Source for LocalFile {
    fn events(&self) -> Vec<Value> {
        let path = crate::library::root().join("calendar.json");
        let json: Value =
            std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        json["events"].as_array().cloned().unwrap_or_default()
    }
}

/// All configured sources, merged and sorted by start time.
pub fn events() -> Vec<Value> {
    let sources: Vec<Box<dyn Source>> = vec![Box::new(LocalFile)];
    let mut all: Vec<Value> = sources.iter().flat_map(|s| s.events()).collect();
    all.sort_by(|a, b| a["start"].as_str().cmp(&b["start"].as_str()));
    all
}
