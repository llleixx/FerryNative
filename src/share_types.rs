// Shared by the tray frontend, the Explorer command and the one-shot sender.
// The menu snapshot is a hint. Never send before checking the live device ID.
use serde::{Deserialize, Serialize};

pub const SNAPSHOT: &str = "FerryNative.devices.json";
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ITEMS: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub id: String,
    pub name: String,
    pub relay: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Selection {
    pub target: Option<Target>,
    pub paths: Vec<String>,
}

pub fn label(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(48)
        .collect();
    name.trim().to_owned()
}
impl Target {
    pub fn title(&self) -> String {
        let text = label(&self.name).replace('&', "&&");
        if self.relay {
            format!("{text}（中转）")
        } else {
            text
        }
    }
}
