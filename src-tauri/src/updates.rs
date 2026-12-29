//! Release notes fetching and version-range filtering for in-app updates.
use crate::state::{run_blocking, IpcError};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::io::Read;
use std::time::Duration;
use tauri::AppHandle;

const REPO: &str = "Gram21/annowltate";
const ALLOWED_HOSTS: [&str; 3] = ["api.github.com", "github.com", "raw.githubusercontent.com"];
const MAX_REDIRECTS: usize = 5;
const MAX_PAGES: usize = 5;
const PER_PAGE: usize = 100;
const MAX_BYTES: usize = 2 << 20;
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseNote {
    pub version: String,
    pub date: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreId {
    Num(u64),
    Str(String),
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Num(_), Self::Str(_)) => Ordering::Less,
            (Self::Str(_), Self::Num(_)) => Ordering::Greater,
            (Self::Str(a), Self::Str(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<PreId>,
}

impl SemVer {
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim();
        let s = s
            .strip_prefix('v')
            .or_else(|| s.strip_prefix('V'))
            .unwrap_or(s);
        let s = s.split_once('+').map_or(s, |(before, _)| before);
        let (core, pre_str) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (s, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next()?.parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let mut pre = Vec::new();
        if let Some(p) = pre_str {
            if p.is_empty() {
                return None;
            }
            for id in p.split('.') {
                if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                    return None;
                }
                if id.bytes().all(|b| b.is_ascii_digit()) {
                    pre.push(PreId::Num(id.parse::<u64>().ok()?));
                } else {
                    pre.push(PreId::Str(id.to_owned()));
                }
            }
        }
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    pub(crate) fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }

    pub(crate) fn canonical(&self) -> String {
        let base = format!("{}.{}.{}", self.major, self.minor, self.patch);
        if self.pre.is_empty() {
            base
        } else {
            let ids: Vec<String> = self
                .pre
                .iter()
                .map(|p| match p {
                    PreId::Num(n) => n.to_string(),
                    PreId::Str(s) => s.clone(),
                })
                .collect();
            format!("{base}-{}", ids.join("."))
        }
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn redirect_ok(url: &str, hops: usize) -> bool {
    if hops >= MAX_REDIRECTS {
        return false;
    }
    matches!(
        url.strip_prefix("https://").and_then(|r| r.split('/').next()),
        Some(host) if ALLOWED_HOSTS.contains(&host)
    )
}

fn http_client() -> Result<reqwest::blocking::Client, String> {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    reqwest::blocking::Client::builder()
        .user_agent(format!("annowltate/{}", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if redirect_ok(attempt.url().as_str(), attempt.previous().len()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())
}

fn fetch_text(
    client: &reqwest::blocking::Client,
    url: &str,
    accept: Option<&str>,
) -> Result<String, String> {
    let mut req = client.get(url);
    if let Some(a) = accept {
        req = req.header(reqwest::header::ACCEPT, a);
    }
    let res = req.send().map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(res.status().to_string());
    }
    let mut buf = Vec::new();
    res.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() > MAX_BYTES {
        return Err("response too large".to_owned());
    }
    String::from_utf8(buf).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
}

fn normalize_body(raw: &str) -> String {
    raw.replace("\r\n", "\n").trim().to_owned()
}

fn iso_date(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.len() >= 10
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && s[..4].bytes().all(|b| b.is_ascii_digit())
        && s[5..7].bytes().all(|b| b.is_ascii_digit())
        && s[8..10].bytes().all(|b| b.is_ascii_digit())
    {
        Some(s[..10].to_owned())
    } else {
        None
    }
}

fn filter_github_releases(
    releases: Vec<GhRelease>,
    from: &SemVer,
    to: &SemVer,
) -> Vec<ReleaseNote> {
    let allow_pre = to.is_prerelease();
    let mut seen = HashSet::new();
    let mut matched: Vec<(SemVer, ReleaseNote)> = Vec::new();
    for r in releases {
        if r.draft {
            continue;
        }
        if !allow_pre && r.prerelease {
            continue;
        }
        let Some(v) = SemVer::parse(&r.tag_name) else {
            continue;
        };
        if !allow_pre && v.is_prerelease() {
            continue;
        }
        if v <= *from || v > *to {
            continue;
        }
        let version = v.canonical();
        if !seen.insert(version.clone()) {
            continue;
        }
        matched.push((
            v,
            ReleaseNote {
                version,
                date: iso_date(r.published_at.as_deref()),
                body: normalize_body(r.body.as_deref().unwrap_or("")),
            },
        ));
    }
    matched.sort_by(|(a, _), (b, _)| b.cmp(a));
    matched.into_iter().map(|(_, note)| note).collect()
}

fn parse_changelog_heading(line: &str) -> Option<(SemVer, Option<String>)> {
    let rest = line.strip_prefix("## ")?.trim();
    let (ver_token, tail) = if let Some(after_open) = rest.strip_prefix('[') {
        let (inside, after_close) = after_open.split_once(']')?;
        (inside.trim(), after_close.trim())
    } else {
        let mut split = rest.splitn(2, char::is_whitespace);
        (split.next()?.trim(), split.next().unwrap_or("").trim())
    };
    let version = SemVer::parse(ver_token)?;
    let date = tail
        .strip_prefix('-')
        .map(str::trim)
        .and_then(|d| iso_date(Some(d)));
    Some((version, date))
}

fn parse_changelog_between(markdown: &str, from: &SemVer, to: &SemVer) -> Vec<ReleaseNote> {
    let allow_pre = to.is_prerelease();
    let mut sections: Vec<(SemVer, Option<String>, Vec<&str>)> = Vec::new();
    let mut current: Option<(SemVer, Option<String>, Vec<&str>)> = None;

    for raw_line in markdown.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.starts_with("## ") {
            if let Some(prev) = current.take() {
                sections.push(prev);
            }
            if let Some((ver, date)) = parse_changelog_heading(line) {
                current = Some((ver, date, Vec::new()));
            }
        } else if let Some((_, _, lines)) = current.as_mut() {
            lines.push(line);
        }
    }
    if let Some(last) = current {
        sections.push(last);
    }

    let mut seen = HashSet::new();
    let mut matched: Vec<(SemVer, ReleaseNote)> = Vec::new();
    for (v, date, lines) in sections {
        if !allow_pre && v.is_prerelease() {
            continue;
        }
        if v <= *from || v > *to {
            continue;
        }
        let version = v.canonical();
        if !seen.insert(version.clone()) {
            continue;
        }
        matched.push((
            v,
            ReleaseNote {
                version,
                date,
                body: normalize_body(&lines.join("\n")),
            },
        ));
    }
    matched.sort_by(|(a, _), (b, _)| b.cmp(a));
    matched.into_iter().map(|(_, note)| note).collect()
}

fn fetch_github_releases(
    client: &reqwest::blocking::Client,
    from: &SemVer,
    to: &SemVer,
) -> Result<Vec<ReleaseNote>, String> {
    let mut all: Vec<GhRelease> = Vec::new();
    for page in 1..=MAX_PAGES {
        let url =
            format!("https://api.github.com/repos/{REPO}/releases?per_page={PER_PAGE}&page={page}");
        let text = fetch_text(client, &url, Some("application/vnd.github+json"))?;
        let batch: Vec<GhRelease> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let count = batch.len();
        let reached_from = batch
            .iter()
            .filter_map(|r| SemVer::parse(&r.tag_name))
            .min()
            .is_some_and(|oldest| oldest <= *from);
        all.extend(batch);
        if count < PER_PAGE || reached_from {
            break;
        }
    }
    Ok(filter_github_releases(all, from, to))
}

fn fetch_changelog_fallback(
    client: &reqwest::blocking::Client,
    from: &SemVer,
    to: &SemVer,
) -> Result<Vec<ReleaseNote>, String> {
    let url = format!(
        "https://raw.githubusercontent.com/{REPO}/v{}/CHANGELOG.md",
        to.canonical()
    );
    let text = fetch_text(client, &url, None)?;
    Ok(parse_changelog_between(&text, from, to))
}

/// REQ-PLT-50: fetch release notes for all versions strictly newer than `from` up to `to`.
#[tauri::command]
pub async fn update_release_notes(
    app: AppHandle,
    from: Option<String>,
    to: String,
) -> Result<Vec<ReleaseNote>, IpcError> {
    let from_raw = from
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| app.package_info().version.to_string());
    let from_v = SemVer::parse(&from_raw).ok_or(IpcError {
        code: "update.invalid_version",
        detail: from_raw,
    })?;
    let to_v = SemVer::parse(&to).ok_or(IpcError {
        code: "update.invalid_version",
        detail: to,
    })?;
    if to_v <= from_v {
        return Ok(Vec::new());
    }
    run_blocking(move || {
        let client = http_client().map_err(|detail| IpcError {
            code: "update.notes_failed",
            detail,
        })?;
        match fetch_github_releases(&client, &from_v, &to_v) {
            Ok(notes) if !notes.is_empty() => Ok(notes),
            first => match fetch_changelog_fallback(&client, &from_v, &to_v) {
                Ok(notes) if !notes.is_empty() => Ok(notes),
                Ok(_) => match first {
                    Ok(empty) => Ok(empty),
                    Err(detail) => Err(IpcError {
                        code: "update.notes_failed",
                        detail,
                    }),
                },
                Err(fallback_err) => match first {
                    Ok(empty) => Ok(empty),
                    Err(_) => Err(IpcError {
                        code: "update.notes_failed",
                        detail: fallback_err,
                    }),
                },
            },
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-PLT-50
    #[test]
    fn semver_parses_and_orders_numerically() {
        let v = |s| SemVer::parse(s).unwrap();
        assert!(v("v0.10.0") > v("0.8.0"));
        assert!(v("0.8.0") > v("0.7.2"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.2") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.10") > v("1.0.0-rc.2"));
        assert!(v("1.0.0-beta") > v("1.0.0-alpha.1"));
        assert_eq!(v("v0.8.0+meta").canonical(), "0.8.0");
        assert!(SemVer::parse("not-a-version").is_none());
        assert!(SemVer::parse("1.2").is_none());
        assert!(SemVer::parse("1.2.3-").is_none());
        assert!(SemVer::parse("../evil").is_none());
    }

    /// REQ-PLT-50
    #[test]
    fn redirects_stay_on_https_github_hosts_and_are_capped() {
        assert!(redirect_ok("https://api.github.com/repos/a/b", 0));
        assert!(redirect_ok("https://raw.githubusercontent.com/a/b", 1));
        assert!(!redirect_ok("https://evil.example/a", 0));
        assert!(!redirect_ok("http://api.github.com/a", 0));
        assert!(!redirect_ok("https://api.github.com/a", MAX_REDIRECTS));
    }

    /// REQ-PLT-50
    #[test]
    fn github_releases_are_filtered_to_between_from_and_to_newest_first() {
        let raw = r####"[
            {"tag_name":"v0.9.0","draft":false,"prerelease":false,"published_at":"2027-01-10T00:00:00Z","body":"Future"},
            {"tag_name":"v0.8.0","draft":false,"prerelease":false,"published_at":"2026-12-29T19:00:00Z","body":"### Added\r\n\r\n- Fast"},
            {"tag_name":"v0.8.0-rc.1","draft":false,"prerelease":true,"published_at":"2026-12-28T00:00:00Z","body":"RC"},
            {"tag_name":"v0.7.3","draft":true,"prerelease":false,"published_at":"2026-12-25T00:00:00Z","body":"Draft"},
            {"tag_name":"v0.7.1","draft":false,"prerelease":false,"published_at":"2026-12-21T17:00:00Z","body":"Fix 1"},
            {"tag_name":"v0.7.2","draft":false,"prerelease":false,"published_at":"2026-12-22T12:00:00Z","body":"Fix 2"},
            {"tag_name":"v0.7.0","draft":false,"prerelease":false,"published_at":"2026-12-21T16:00:00Z","body":"Installed"},
            {"tag_name":"v0.6.0","draft":false,"prerelease":false,"published_at":"2026-12-18T18:00:00Z","body":"Old"},
            {"tag_name":"ocr-assets","draft":false,"prerelease":false,"published_at":null,"body":"Ignored"}
        ]"####;
        let releases: Vec<GhRelease> = serde_json::from_str(raw).unwrap();
        let notes = filter_github_releases(
            releases,
            &SemVer::parse("0.7.0").unwrap(),
            &SemVer::parse("0.8.0").unwrap(),
        );
        assert_eq!(
            notes,
            vec![
                ReleaseNote {
                    version: "0.8.0".into(),
                    date: Some("2026-12-29".into()),
                    body: "### Added\n\n- Fast".into(),
                },
                ReleaseNote {
                    version: "0.7.2".into(),
                    date: Some("2026-12-22".into()),
                    body: "Fix 2".into(),
                },
                ReleaseNote {
                    version: "0.7.1".into(),
                    date: Some("2026-12-21".into()),
                    body: "Fix 1".into(),
                },
            ]
        );
    }

    /// REQ-PLT-50
    #[test]
    fn changelog_fallback_extracts_versions_between_from_and_to() {
        let md = "\
# Changelog

## [Unreleased]

- Pending

## [0.8.0] - 2026-12-29

### Added

- Homebrew install.

## [0.7.2] - 2026-12-22

### Fixed

- Tile scale.

## [0.7.0] - 2026-12-21

- Already installed.
";
        let notes = parse_changelog_between(
            md,
            &SemVer::parse("0.7.0").unwrap(),
            &SemVer::parse("0.8.0").unwrap(),
        );
        assert_eq!(
            notes,
            vec![
                ReleaseNote {
                    version: "0.8.0".into(),
                    date: Some("2026-12-29".into()),
                    body: "### Added\n\n- Homebrew install.".into(),
                },
                ReleaseNote {
                    version: "0.7.2".into(),
                    date: Some("2026-12-22".into()),
                    body: "### Fixed\n\n- Tile scale.".into(),
                },
            ]
        );
    }
}
