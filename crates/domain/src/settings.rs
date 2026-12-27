use serde::{Deserialize, Serialize};

pub const RECENT_MAX: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: String,
    pub page: u32,
    pub zoom: f32,
}

/// One open tab of the last session. The core sets `path`. The WebView never sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionTab {
    pub path: String,
    pub group: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    pub page: u32,
    pub zoom: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionGroup {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub collapsed: bool,
}

/// Tabs in tab bar order, with groups and the index of the active tab.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<SessionTab>,
    #[serde(default)]
    pub groups: Vec<SessionGroup>,
    pub active: Option<usize>,
}

/// What the application does with the last session at start (REQ-TAB-160, REQ-TAB-161, REQ-TAB-162).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionStart {
    #[default]
    Restore,
    Ask,
    Empty,
}

/// Reads the former `restore_session` flag: `true` restores, `false` starts empty.
fn session_start_compat<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<SessionStart, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Compat {
        Flag(bool),
        Mode(SessionStart),
    }
    Ok(match Compat::deserialize(d)? {
        Compat::Flag(true) => SessionStart::Restore,
        Compat::Flag(false) => SessionStart::Empty,
        Compat::Mode(mode) => mode,
    })
}

pub const SETTLE_MIN_MS: u64 = 100;
pub const SETTLE_MAX_MS: u64 = 5000;
pub const SETTLE_DEFAULT_MS: u64 = 300;

fn settle_default() -> u64 {
    SETTLE_DEFAULT_MS
}

/// Persistent user state. Most recent file first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub recent: Vec<RecentFile>,
    #[serde(default)]
    pub session: Session,
    #[serde(default)]
    pub allowed_domains: Vec<String>,
    #[serde(default)]
    pub signatures: Vec<String>,
    /// Editor for inverse search: program, then arguments. `%f`, `%l`, `%c` are replaced.
    #[serde(default)]
    pub synctex_editor: Vec<String>,
    #[serde(
        alias = "restore_session",
        default,
        deserialize_with = "session_start_compat"
    )]
    pub session_start: SessionStart,
    /// Session of the last launch or action that had tabs. Kept while `session_start` is not `Restore`.
    #[serde(default)]
    pub last_session: Session,
    /// Groups saved and closed by the user. Each entry holds one group and its tabs (REQ-TAB-114).
    #[serde(default)]
    pub saved_groups: Vec<Session>,
    #[serde(default = "settle_default")]
    pub settle_ms: u64,
    /// Last window position and size: x, y, width, height in physical pixels.
    #[serde(default)]
    pub window: Option<[i32; 4]>,
    /// Whether the last window was maximised. Restored on start (REQ-PLT-140).
    #[serde(default)]
    pub window_maximized: bool,
    /// Name written to `/T` of every annotation the application creates.
    #[serde(default)]
    pub author: String,
    /// Stored interface language tag. Empty means the system default.
    #[serde(default)]
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            session: Session::default(),
            allowed_domains: Vec::new(),
            signatures: Vec::new(),
            synctex_editor: Vec::new(),
            session_start: SessionStart::Restore,
            last_session: Session::default(),
            saved_groups: Vec::new(),
            settle_ms: SETTLE_DEFAULT_MS,
            window: None,
            window_maximized: false,
            author: String::new(),
            language: String::new(),
        }
    }
}

impl Settings {
    /// Settle interval for live reload, kept inside 100 ms to 5000 ms (REQ-LIV-40).
    pub fn settle(&self) -> u64 {
        self.settle_ms.clamp(SETTLE_MIN_MS, SETTLE_MAX_MS)
    }

    pub fn set_settle(&mut self, ms: u64) {
        self.settle_ms = ms.clamp(SETTLE_MIN_MS, SETTLE_MAX_MS);
    }

    /// Move `path` to the front, keeping its stored view. Cap the list at `RECENT_MAX`.
    pub fn touch(&mut self, path: &str) {
        let entry = match self.recent.iter().position(|r| r.path == path) {
            Some(i) => self.recent.remove(i),
            None => RecentFile {
                path: path.to_owned(),
                page: 0,
                zoom: 1.0,
            },
        };
        self.recent.insert(0, entry);
        self.recent.truncate(RECENT_MAX);
    }

    pub fn allow_domain(&mut self, host: &str) {
        if !self.allowed_domains.iter().any(|d| d == host) {
            self.allowed_domains.push(host.to_owned());
        }
    }

    pub fn set_view(&mut self, path: &str, page: u32, zoom: f32) {
        if let Some(r) = self.recent.iter_mut().find(|r| r.path == path) {
            r.page = page;
            r.zoom = zoom;
        }
    }

    pub fn view(&self, path: &str) -> Option<(u32, f32)> {
        self.recent
            .iter()
            .find(|r| r.path == path)
            .map(|r| (r.page, r.zoom))
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    /// REQ-VIW-350
    #[test]
    fn recent_list_is_capped_and_most_recent_first() {
        let mut s = Settings::default();
        for i in 0..12 {
            s.touch(&format!("/f{i}.pdf"));
        }
        assert_eq!(s.recent.len(), RECENT_MAX);
        assert_eq!(s.recent[0].path, "/f11.pdf");
        s.touch("/f5.pdf");
        assert_eq!(s.recent[0].path, "/f5.pdf");
        assert_eq!(s.recent.len(), RECENT_MAX);
    }

    /// REQ-ANN-110
    #[test]
    fn author_defaults_to_empty() {
        assert_eq!(Settings::default().author, "");
    }

    /// REQ-VIW-340
    #[test]
    fn view_state_survives_reopen() {
        let mut s = Settings::default();
        s.touch("/a.pdf");
        s.set_view("/a.pdf", 7, 1.5);
        s.touch("/b.pdf");
        s.touch("/a.pdf");
        assert_eq!(s.view("/a.pdf"), Some((7, 1.5)));
        assert_eq!(s.view("/none.pdf"), None);
    }
}
