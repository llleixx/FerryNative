use crate::pb::Config;
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

const NAMED: &[(&str, u16)] = &[
    ("space", 32),
    ("tab", 9),
    ("enter", 13),
    ("backspace", 8),
    ("delete", 46),
    ("insert", 45),
    ("home", 36),
    ("end", 35),
    ("pageup", 33),
    ("pagedown", 34),
    ("up", 38),
    ("down", 40),
    ("left", 37),
    ("right", 39),
    ("comma", 188),
    ("period", 190),
    ("slash", 191),
    ("semicolon", 186),
    ("quote", 222),
    ("bracketleft", 219),
    ("bracketright", 221),
    ("backslash", 220),
    ("minus", 189),
    ("equal", 187),
    ("backquote", 192),
];
const MODS: [(&str, HOT_KEY_MODIFIERS); 4] = [
    ("ctrl", MOD_CONTROL),
    ("alt", MOD_ALT),
    ("shift", MOD_SHIFT),
    ("meta", MOD_WIN),
];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Binding {
    mods: HOT_KEY_MODIFIERS,
    key: u16,
}
impl Binding {
    pub fn parse(input: &str) -> Option<Self> {
        let text = input.trim().to_ascii_lowercase().replace(' ', "");
        let mut parts = if text.is_empty() { "alt+v" } else { &text }.rsplit('+');
        let k = parts.next()?;
        let key = if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() {
            k.as_bytes()[0].to_ascii_uppercase() as u16
        } else if let Some(n) = k.strip_prefix('f') {
            let n = n.parse::<u16>().ok()?;
            if !(1..=24).contains(&n) {
                return None;
            }
            111 + n
        } else {
            NAMED.iter().find(|(name, _)| *name == k)?.1
        };
        let mut mods = HOT_KEY_MODIFIERS(0);
        for p in parts {
            let name = match p {
                "win" | "super" | "cmd" | "command" => "meta",
                "control" => "ctrl",
                "opt" | "option" => "alt",
                _ => p,
            };
            let bit = MODS.iter().find(|(m, _)| *m == name)?.1;
            if mods.contains(bit) {
                return None;
            }
            mods |= bit;
        }
        if mods.0 == 0 && !(112..=135).contains(&key) {
            return None;
        }
        Some(Self { mods, key })
    }
    pub fn encoded(self) -> String {
        let mut parts = MODS
            .iter()
            .filter(|(_, m)| self.mods.contains(*m))
            .map(|(name, _)| name.to_string())
            .collect::<Vec<_>>();
        parts.push(match self.key {
            48..=57 | 65..=90 => (self.key as u8 as char).to_ascii_lowercase().to_string(),
            112..=135 => format!("f{}", self.key - 111),
            _ => NAMED
                .iter()
                .find(|(_, vk)| *vk == self.key)
                .map(|p| p.0)
                .unwrap_or("")
                .into(),
        });
        parts.join("+")
    }
    pub fn label(self) -> String {
        self.encoded()
            .split('+')
            .map(|part| match part {
                "ctrl" => "Ctrl".into(),
                "alt" => "Alt".into(),
                "meta" => "Win".into(),
                "shift" => "Shift".into(),
                key => key.to_ascii_uppercase(),
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }
    pub unsafe fn capture(vk: u16) -> Option<Self> {
        let mut mods = HOT_KEY_MODIFIERS(0);
        for (k, m) in [
            (VK_CONTROL, MOD_CONTROL),
            (VK_MENU, MOD_ALT),
            (VK_SHIFT, MOD_SHIFT),
            (VK_LWIN, MOD_WIN),
            (VK_RWIN, MOD_WIN),
        ] {
            if GetKeyState(k.0 as i32) < 0 {
                mods |= m;
            }
        }
        let candidate = Self { mods, key: vk };
        Self::parse(&candidate.encoded()).filter(|key| *key == candidate)
    }
    pub unsafe fn register(self, h: HWND, id: i32) -> bool {
        RegisterHotKey(h, id, self.mods | MOD_NOREPEAT, self.key as u32).is_ok()
    }
}

pub fn valid_server(address: &str) -> bool {
    let Ok(uri) = address.parse::<tonic::codegen::http::Uri>() else {
        return false;
    };
    let Some(authority) = uri.authority() else {
        return false;
    };
    let host = authority.host();
    if host.is_empty()
        || authority.as_str().contains('@')
        || address.contains('#')
        || address.contains('\\')
        || address
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return false;
    }
    if let Some((_, port)) = authority.as_str().rsplit_once(':') {
        if !port.ends_with(']') && !matches!(port.parse::<u16>(), Ok(1..=65535)) {
            return false;
        }
    }
    matches!(uri.scheme_str(), Some("wss" | "ws"))
}

#[derive(Clone, Debug)]
pub enum Preference {
    Shortcut(String),
    Network { mode: i32, address: String },
}
impl Preference {
    pub fn apply(self, c: &mut Config) -> bool {
        match self {
            Self::Shortcut(value) => {
                let Some(binding) = Binding::parse(&value) else {
                    return false;
                };
                c.quick_paste_hotkey = if binding == Binding::parse("").unwrap() {
                    String::new()
                } else {
                    binding.encoded()
                };
            }
            Self::Network { mode, address } => {
                if !(1..=3).contains(&mode) || (mode == 3 && !valid_server(&address)) {
                    return false;
                }
                c.service_mode = mode;
                if mode == 3 {
                    c.custom_signaling_url = address.clone();
                    c.signaling_url = address;
                } else {
                    c.signaling_url.clear();
                }
                if mode == 1 {
                    c.lan_disabled = false;
                }
            }
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inherits_official_shortcuts() {
        assert_eq!(Binding::parse("").unwrap().label(), "Alt + V");
        for text in [
            "ctrl+shift+v",
            "alt+f1",
            "meta+space",
            "ctrl+alt+equal",
            "f24",
            "alt+1",
        ] {
            assert_eq!(Binding::parse(text).unwrap().encoded(), text);
        }
        for (name, _) in NAMED {
            let k = format!("alt+{name}");
            assert_eq!(Binding::parse(&k).unwrap().encoded(), k);
        }
        for text in [
            "a",
            "ctrl",
            "ctrl+ctrl+b",
            "ctrl+alt+",
            "f25",
            "ctrl+f0",
            "bogus+v",
        ] {
            assert!(Binding::parse(text).is_none());
        }
    }
    #[test]
    fn service_round_trip() {
        let mut c = Config {
            quick_paste_hotkey: "ctrl+alt+x".into(),
            sync_file: false,
            ..Config::default()
        };
        let url = "wss://relay.example.org:443/signal";
        for mode in [3, 2, 1] {
            assert!(Preference::Network {
                mode,
                address: if mode == 3 {
                    url.to_string()
                } else {
                    String::new()
                }
            }
            .apply(&mut c));
            assert_eq!(c.service_mode, mode);
            assert_eq!(c.custom_signaling_url, url);
            assert_eq!(c.signaling_url, if mode == 3 { url } else { "" });
            assert_eq!(c.quick_paste_hotkey, "ctrl+alt+x");
        }
        assert!(Preference::Shortcut("alt+v".into()).apply(&mut c));
        assert_eq!(c.quick_paste_hotkey, "");
        assert!(!c.sync_file);
        for bad in [
            "",
            "http://example.com",
            "wss://",
            "wss://x:66666",
            "ws://name:pass@host/signal",
            "wss://a b",
        ] {
            assert!(!valid_server(bad), "{bad}");
        }
        assert!(valid_server("ws://127.0.0.1:8787/signal"));
    }
}
