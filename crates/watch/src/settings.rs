use crate::fs::{atomic_write_mode, io_err, parent_dir};
use annowltate_domain::{Result, Settings, SettingsStore};
use std::path::PathBuf;

pub struct JsonSettings(pub PathBuf);

impl SettingsStore for JsonSettings {
    #[allow(clippy::disallowed_methods)]
    fn load(&self) -> Settings {
        let Ok(bytes) = std::fs::read(&self.0) else {
            return Settings::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let _ = std::fs::rename(&self.0, self.0.with_extension("json.bak"));
            Settings::default()
        })
    }

    #[allow(clippy::disallowed_methods)]
    fn save(&self, settings: &Settings) -> Result<()> {
        std::fs::create_dir_all(parent_dir(&self.0)).map_err(io_err)?;
        let bytes = serde_json::to_vec_pretty(settings).map_err(io_err)?;
        atomic_write_mode(&self.0, &bytes, Some(0o600)).map_err(io_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::{atomic_write, path_exists, FsSource};
    use annowltate_domain::{Session, SessionGroup, SessionStart, SessionTab, SourceFiles};
    use std::path::Path;

    /// REQ-VIW-340
    #[test]
    fn settings_round_trip_and_corrupt_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("sub/settings.json"));
        assert_eq!(store.load(), Settings::default());
        let mut s = Settings::default();
        s.touch("/a.pdf");
        s.set_view("/a.pdf", 3, 2.0);
        store.save(&s).unwrap();
        assert_eq!(store.load(), s);
        atomic_write(&store.0, b"{not json").unwrap();
        assert_eq!(store.load(), Settings::default());
        assert_eq!(
            FsSource
                .read_all(&store.0.with_extension("json.bak"))
                .unwrap(),
            b"{not json"
        );
        assert!(!path_exists(&store.0));
    }

    /// REQ-LIV-40
    #[test]
    fn settle_interval_defaults_to_300_and_stays_in_range() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        let mut s = store.load();
        assert_eq!(s.settle(), 300);
        s.set_settle(50);
        assert_eq!(s.settle(), 100);
        s.set_settle(90_000);
        assert_eq!(s.settle(), 5000);
        s.set_settle(750);
        store.save(&s).unwrap();
        assert_eq!(store.load().settle(), 750);
        atomic_write(&store.0, br#"{"recent":[],"settle_ms":1}"#).unwrap();
        assert_eq!(store.load().settle(), 100);
    }

    /// REQ-ANN-110
    #[test]
    fn author_persists_and_old_settings_files_load_without_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        atomic_write(&store.0, br#"{"recent":[]}"#).unwrap();
        assert_eq!(store.load().author, "");
        let s = Settings {
            author: "Ada".into(),
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().author, "Ada");
    }

    /// REQ-CFG-50
    #[test]
    fn language_persists_and_old_settings_files_load_without_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        atomic_write(&store.0, br#"{"recent":[]}"#).unwrap();
        assert_eq!(store.load().language, "");
        let s = Settings {
            language: "de".into(),
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().language, "de");
    }

    /// REQ-SIG-60, REQ-SIG-70
    #[test]
    fn signature_library_persists_and_deletion_removes_the_data() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        let mut s = Settings {
            signatures: vec!["SIGDATA1".into(), "SIGDATA2".into()],
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().signatures, s.signatures);
        s.signatures.remove(0);
        store.save(&s).unwrap();
        let raw = String::from_utf8(FsSource.read_all(&store.0).unwrap()).unwrap();
        assert!(!raw.contains("SIGDATA1") && raw.contains("SIGDATA2"));
    }

    /// REQ-SIG-80
    #[cfg(unix)]
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn settings_file_is_readable_by_the_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("sub/settings.json"));
        store.save(&Settings::default()).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&store.0), 0o600);
        std::fs::set_permissions(&store.0, std::fs::Permissions::from_mode(0o644)).unwrap();
        store.save(&Settings::default()).unwrap();
        assert_eq!(mode(&store.0), 0o600);
    }

    /// REQ-TAB-160, REQ-TAB-161, REQ-TAB-162
    #[test]
    fn session_start_defaults_to_restore_and_reads_the_old_flag() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        atomic_write(&store.0, br#"{"recent":[]}"#).unwrap();
        assert_eq!(store.load().session_start, SessionStart::Restore);
        atomic_write(&store.0, br#"{"recent":[],"restore_session":false}"#).unwrap();
        assert_eq!(store.load().session_start, SessionStart::Empty);
        let s = Settings {
            session_start: SessionStart::Ask,
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().session_start, SessionStart::Ask);
    }

    /// REQ-PLT-140
    #[test]
    fn window_geometry_persists_and_defaults_to_none() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        atomic_write(&store.0, br#"{"recent":[]}"#).unwrap();
        assert_eq!(store.load().window, None);
        let s = Settings {
            window: Some([10, 20, 900, 700]),
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().window, Some([10, 20, 900, 700]));
    }

    /// REQ-TAB-160
    #[test]
    fn session_round_trips_with_groups_and_active_tab() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonSettings(dir.path().join("settings.json"));
        let s = Settings {
            session: Session {
                tabs: vec![SessionTab {
                    path: "/a.pdf".into(),
                    group: Some("g".into()),
                    pinned: true,
                    page: 4,
                    zoom: 1.5,
                    name: None,
                }],
                groups: vec![SessionGroup {
                    id: "g".into(),
                    name: "Papers".into(),
                    color: "#3d7a9c".into(),
                    collapsed: false,
                }],
                active: Some(0),
            },
            ..Settings::default()
        };
        store.save(&s).unwrap();
        assert_eq!(store.load().session, s.session);
    }
}
