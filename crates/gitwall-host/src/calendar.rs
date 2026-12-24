//! Events for the calendar shown on the wallpaper, from `calendar.json` next to the exe:
//!   { "events": [ { "title": "Dentist", "start": "2026-12-11T15:00", "end": "2026-12-11T16:00", "allDay": false } ] }
use serde_json::Value;

/// The events as JSON objects with `title`, `start`, `end` (ISO 8601) and `allDay`, sorted by start.
pub fn events() -> Vec<Value> {
    let path = crate::library::root().join("calendar.json");
    let json: Value =
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut events = json["events"].as_array().cloned().unwrap_or_default();
    events.sort_by(|a, b| a["start"].as_str().cmp(&b["start"].as_str()));
    events
}
