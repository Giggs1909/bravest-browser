//! Settings + filter-list storage under %APPDATA%\Bravest.

use crate::shields::ShieldsConfig;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

fn default_zoom() -> f64 {
    1.0
}

fn default_theme() -> String {
    "amoled".to_string()
}

fn default_accent() -> String {
    "#ffffff".to_string()
}

fn default_custom_bg() -> String {
    "#000000".to_string()
}

fn default_custom_panel() -> String {
    "#0d0d0d".to_string()
}

fn default_custom_fg() -> String {
    "#ffffff".to_string()
}

/// One completed or in-flight download, kept newest last in `Config::downloads`.
#[derive(Serialize, Deserialize, Clone)]
pub struct DownloadEntry {
    pub url: String,
    pub name: String,
    pub path: String,
    pub ok: bool,
    pub ts: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub shields: ShieldsConfig,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub history: Vec<String>,
    /// Starred URLs, newest last.
    #[serde(default)]
    pub bookmarks: Vec<String>,
    /// Search engine key ("brave" | "google" | "duckduckgo" | "bing");
    /// empty means the default. Written by the Settings page.
    #[serde(default)]
    pub search_engine: String,
    /// False until the welcome page has been shown once.
    #[serde(default)]
    pub welcomed: bool,
    /// Tabs open at the last change, http(s) only. Written on every tab change
    /// rather than only at exit, so a crash or a kill costs nothing.
    #[serde(default)]
    pub session: Vec<String>,
    /// Index into `session` of the tab that was active.
    #[serde(default)]
    pub session_active: u32,
    /// Per-host page zoom, keyed by hostname. 1.0 is never stored: an entry
    /// exists only while the user has zoomed that site off default.
    #[serde(default)]
    pub zoom: HashMap<String, f64>,
    /// URLs of pinned tabs, so the pinned strip survives a restart. Kept in
    /// step with the open tabs: closing a pinned tab drops its URL here.
    #[serde(default)]
    pub pinned: Vec<String>,
    /// Bookmarks bar visibility. Default on; Ctrl+Shift+B and Settings flip it.
    #[serde(default = "default_true")]
    pub show_bookmarks: bool,
    /// Startup behaviour: true restores the last session, false opens a plain
    /// new-tab page.
    #[serde(default = "default_true")]
    pub restore_session: bool,
    /// Custom new-tab tiles (http/https URLs). Empty means derive them from
    /// the six most recent hosts in history.
    #[serde(default)]
    pub ntp_sites: Vec<String>,
    /// Last window geometry as (x, y, width, height) in physical pixels.
    /// Written on close; the next launch reopens the same box.
    #[serde(default)]
    pub window: Option<[i32; 4]>,
    /// Window was maximized when it closed.
    #[serde(default)]
    pub maximized: bool,
    /// Closing the last tab quits the browser instead of leaving a blank
    /// new-tab window behind.
    #[serde(default)]
    pub close_last_tab_exits: bool,
    /// Page zoom applied to hosts with no per-site entry. 1.0 is the default.
    #[serde(default = "default_zoom")]
    pub default_zoom: f64,
    /// Custom search template. `{q}` is replaced with the encoded query.
    /// Empty means the built-in engines in `search_engine` are used.
    #[serde(default)]
    pub search_url: Option<String>,
    /// HTTPS-Only mode: plain-http navigations are rewritten to https before
    /// the page loads. Loopback, private ranges and .onion are exempt because
    /// no certificate can exist for them.
    #[serde(default)]
    pub https_only: bool,
    /// Download history, newest last. Written by the wry download handlers.
    #[serde(default)]
    pub downloads: Vec<DownloadEntry>,
    /// Appearance preset: amoled | graphite | midnight | nord | light | custom.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Accent colour (#rrggbb) for highlights, focus rings and primary buttons.
    #[serde(default = "default_accent")]
    pub accent: String,
    /// Custom theme background (#rrggbb), used while `theme` is "custom".
    #[serde(default = "default_custom_bg")]
    pub custom_bg: String,
    /// Custom theme panel surface (#rrggbb).
    #[serde(default = "default_custom_panel")]
    pub custom_panel: String,
    /// Custom theme foreground text (#rrggbb).
    #[serde(default = "default_custom_fg")]
    pub custom_fg: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            shields: ShieldsConfig::default(),
            homepage: None,
            history: Vec::new(),
            bookmarks: Vec::new(),
            search_engine: String::new(),
            welcomed: false,
            session: Vec::new(),
            session_active: 0,
            zoom: HashMap::new(),
            pinned: Vec::new(),
            show_bookmarks: true,
            restore_session: true,
            ntp_sites: Vec::new(),
            window: None,
            maximized: false,
            close_last_tab_exits: false,
            default_zoom: 1.0,
            search_url: None,
            https_only: false,
            downloads: Vec::new(),
            theme: default_theme(),
            accent: default_accent(),
            custom_bg: default_custom_bg(),
            custom_panel: default_custom_panel(),
            custom_fg: default_custom_fg(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Bravest");
    let _ = fs::create_dir_all(&dir);
    // Carry settings over from the pre-rename build once.
    let old = base.join("brave-rs").join("config.json");
    if !dir.join("config.json").exists() && old.exists() {
        let _ = fs::copy(old, dir.join("config.json"));
    }
    dir
}

/// Screenshots land here: %USERPROFILE%\Pictures\Bravest.
pub fn pictures_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Pictures").join("Bravest")
}

/// Default download destination: %USERPROFILE%\Downloads.
pub fn downloads_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Downloads")
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load() -> Config {
    match fs::read_to_string(config_path()) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}

pub fn save(cfg: &Config) {
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(config_path(), text);
    }
}

/// User-supplied Extra filter lists: every *.txt under %APPDATA%\Bravest\filters.
pub fn user_lists() -> Vec<String> {
    let dir = data_dir().join("filters");
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("txt") {
                if let Ok(text) = fs::read_to_string(&path) {
                    out.push(text);
                }
            }
        }
    }
    out
}

// --- Theme -----------------------------------------------------------------

fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Parse exactly `#rrggbb` (either hex case) into its three channels.
fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let b = s.as_bytes();
    if b.len() != 7 || b[0] != b'#' {
        return None;
    }
    let pair = |i: usize| Some(hex_digit(b[i])? * 16 + hex_digit(b[i + 1])?);
    Some((pair(1)?, pair(3)?, pair(5)?))
}

fn format_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Canonical `#rrggbb`: lowercase, exact length, no whitespace or shorthand.
pub fn normalize_hex(s: &str) -> Option<String> {
    let (r, g, b) = parse_hex(s)?;
    Some(format_hex(r, g, b))
}

/// Known appearance preset, lowercased; anything else lands on `amoled`.
pub fn normalize_theme(s: &str) -> String {
    let t = s.trim().to_ascii_lowercase();
    match t.as_str() {
        "amoled" | "graphite" | "midnight" | "nord" | "light" | "custom" => t,
        _ => "amoled".to_string(),
    }
}

/// Linear interpolation of two `#rrggbb` colours; `t` 0.0 -> `a`, 1.0 -> `b`.
fn mix_hex(a: &str, b: &str, t: f64) -> String {
    let (ar, ag, ab) = parse_hex(a).unwrap_or((0, 0, 0));
    let (br, bg, bb) = parse_hex(b).unwrap_or((0, 0, 0));
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| ((x as f64) + (y as f64 - x as f64) * t).round() as u8;
    format_hex(lerp(ar, br), lerp(ag, bg), lerp(ab, bb))
}

fn rgba_css(hex: &str, alpha: &str) -> String {
    let (r, g, b) = parse_hex(hex).unwrap_or((0, 0, 0));
    format!("rgba({r},{g},{b},{alpha})")
}

/// WCAG 2.x relative luminance of an sRGB colour, 0.0 (black) to 1.0 (white).
fn relative_luminance(hex: &str) -> f64 {
    let (r, g, b) = parse_hex(hex).unwrap_or((0, 0, 0));
    let lin = |c: u8| {
        let s = c as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// Resolve the stored appearance fields into the flat CSS-variable map every
/// built-in page's head script applies. Invalid stored values fall back to
/// defaults here rather than being written back, so a hand-edited config
/// cannot panic the paint path.
pub fn theme_tokens(cfg: &Config) -> Value {
    let theme = normalize_theme(&cfg.theme);

    let custom_bg = normalize_hex(&cfg.custom_bg).unwrap_or_else(default_custom_bg);
    let custom_panel = normalize_hex(&cfg.custom_panel).unwrap_or_else(default_custom_panel);
    let custom_fg = normalize_hex(&cfg.custom_fg).unwrap_or_else(default_custom_fg);

    // The surface brightness picks the custom scheme and decides whether a
    // white accent is visible at all; white on a light background is invisible,
    // so it becomes the system blue.
    let surface = match theme.as_str() {
        "amoled" => "#000000",
        "graphite" => "#0b0b0c",
        "midnight" => "#05070f",
        "nord" => "#2e3440",
        "light" => "#ffffff",
        _ => custom_bg.as_str(),
    };
    let surface_lum = relative_luminance(surface);

    let mut accent = normalize_hex(&cfg.accent).unwrap_or_else(default_accent);
    if surface_lum > 0.6 && accent == "#ffffff" {
        accent = "#0a84ff".to_string();
    }

    let (bg, panel, strip, frame, omni, line, fg, dim, hover, press, focus, scheme): (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        &'static str,
    ) = match theme.as_str() {
        "graphite" => (
            "#0b0b0c".into(),
            "#141416".into(),
            "#0b0b0c".into(),
            "#101012".into(),
            "#161618".into(),
            "#26262a".into(),
            "#f2f2f2".into(),
            "#9a9aa2".into(),
            rgba_css("#ffffff", ".08"),
            rgba_css("#ffffff", ".14"),
            accent.clone(),
            "dark",
        ),
        "midnight" => (
            "#05070f".into(),
            "#0a0e1c".into(),
            "#05070f".into(),
            "#080b16".into(),
            "#0c1120".into(),
            "#1b2236".into(),
            "#eaf0ff".into(),
            "#8d99b8".into(),
            rgba_css("#78a0ff", ".12"),
            rgba_css("#78a0ff", ".20"),
            accent.clone(),
            "dark",
        ),
        "nord" => (
            "#2e3440".into(),
            "#3b4252".into(),
            "#2e3440".into(),
            "#343b49".into(),
            "#3b4252".into(),
            "#4c566a".into(),
            "#eceff4".into(),
            "#aeb8c8".into(),
            rgba_css("#eceff4", ".08"),
            rgba_css("#eceff4", ".14"),
            accent.clone(),
            "dark",
        ),
        "light" => (
            "#ffffff".into(),
            "#f6f7f9".into(),
            "#f1f3f5".into(),
            "#f8f9fa".into(),
            "#ffffff".into(),
            "#d7dbe0".into(),
            "#16181d".into(),
            "#5f6672".into(),
            rgba_css("#000000", ".06"),
            rgba_css("#000000", ".10"),
            accent.clone(),
            "light",
        ),
        "custom" => (
            custom_bg.clone(),
            custom_panel.clone(),
            custom_bg.clone(),
            custom_bg.clone(),
            custom_panel.clone(),
            mix_hex(&custom_bg, &custom_fg, 0.14),
            custom_fg.clone(),
            mix_hex(&custom_bg, &custom_fg, 0.55),
            rgba_css(&custom_fg, "0.08"),
            rgba_css(&custom_fg, "0.14"),
            accent.clone(),
            if surface_lum > 0.6 { "light" } else { "dark" },
        ),
        // `amoled`: the default preset and the fallback for unknown names;
        // pure black at every layer with a fixed white focus ring.
        _ => (
            "#000000".into(),
            "#000000".into(),
            "#000000".into(),
            "#000000".into(),
            "#000000".into(),
            "#1f1f1f".into(),
            "#ffffff".into(),
            "#9a9a9a".into(),
            rgba_css("#ffffff", ".08"),
            rgba_css("#ffffff", ".14"),
            "#ffffff".into(),
            "dark",
        ),
    };

    json!({
        "bg": bg,
        "panel": panel,
        "strip": strip,
        "frame": frame,
        "omni": omni,
        "line": line,
        "fg": fg,
        "dim": dim,
        "hover": hover,
        "press": press,
        "focus": focus,
        "accent": accent,
        "scheme": scheme,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok<'a>(v: &'a Value, key: &str) -> &'a str {
        v.get(key)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("missing token {key}"))
    }

    #[test]
    fn defaults_carry_theme_fields() {
        let cfg = Config::default();
        assert_eq!(cfg.theme, "amoled");
        assert_eq!(cfg.accent, "#ffffff");
        assert_eq!(cfg.custom_bg, "#000000");
        assert_eq!(cfg.custom_panel, "#0d0d0d");
        assert_eq!(cfg.custom_fg, "#ffffff");
    }

    #[test]
    fn serde_fills_missing_theme_fields_and_roundtrips() {
        let cfg: Config = serde_json::from_str("{\"welcomed\":true}").unwrap();
        assert!(cfg.welcomed);
        assert_eq!(cfg.theme, "amoled");
        assert_eq!(cfg.accent, "#ffffff");
        assert_eq!(cfg.custom_bg, "#000000");
        assert_eq!(cfg.custom_panel, "#0d0d0d");
        assert_eq!(cfg.custom_fg, "#ffffff");

        let mut src = Config::default();
        src.theme = "nord".into();
        src.accent = "#ff8800".into();
        src.custom_bg = "#101010".into();
        src.custom_panel = "#202020".into();
        src.custom_fg = "#e0e0e0".into();
        let text = serde_json::to_string(&src).unwrap();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(back.theme, "nord");
        assert_eq!(back.accent, "#ff8800");
        assert_eq!(back.custom_bg, "#101010");
        assert_eq!(back.custom_panel, "#202020");
        assert_eq!(back.custom_fg, "#e0e0e0");
    }

    #[test]
    fn https_only_defaults_off_and_survives_a_roundtrip() {
        let cfg: Config = serde_json::from_str("{\"welcomed\":true}").unwrap();
        assert!(!cfg.https_only, "old configs must load with HTTPS-Only off");

        let mut src = Config::default();
        src.https_only = true;
        let text = serde_json::to_string(&src).unwrap();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert!(back.https_only);
    }

    #[test]
    fn normalize_hex_accepts_only_six_digit_hex() {
        assert_eq!(normalize_hex("#a1b2c3").as_deref(), Some("#a1b2c3"));
        assert_eq!(normalize_hex("#A1B2C3").as_deref(), Some("#a1b2c3"));
        assert_eq!(normalize_hex("#000000").as_deref(), Some("#000000"));
        for bad in [
            "", "#", "#fff", "a1b2c3", "#a1b2c", "#a1b2c3d", "#a1b2cz", " #a1b2c3", "#a1b2c3 ",
        ] {
            assert_eq!(normalize_hex(bad), None, "should reject {bad:?}");
        }
    }

    #[test]
    fn normalize_theme_falls_back_to_amoled() {
        assert_eq!(normalize_theme("nord"), "nord");
        assert_eq!(normalize_theme(" Custom "), "custom");
        assert_eq!(normalize_theme("light"), "light");
        assert_eq!(normalize_theme("neon"), "amoled");
        assert_eq!(normalize_theme(""), "amoled");
    }

    #[test]
    fn amoled_tokens_are_pure_black() {
        let t = theme_tokens(&Config::default());
        for (k, v) in [
            ("bg", "#000000"),
            ("panel", "#000000"),
            ("strip", "#000000"),
            ("frame", "#000000"),
            ("omni", "#000000"),
            ("line", "#1f1f1f"),
            ("fg", "#ffffff"),
            ("dim", "#9a9a9a"),
            ("hover", "rgba(255,255,255,.08)"),
            ("press", "rgba(255,255,255,.14)"),
            ("focus", "#ffffff"),
            ("accent", "#ffffff"),
            ("scheme", "dark"),
        ] {
            assert_eq!(tok(&t, k), v, "amoled {k}");
        }
    }

    #[test]
    fn invalid_theme_falls_back_to_amoled() {
        let mut cfg = Config::default();
        cfg.theme = "neon".into();
        cfg.accent = "#ff0000".into();
        let t = theme_tokens(&cfg);
        assert_eq!(tok(&t, "bg"), "#000000");
        assert_eq!(tok(&t, "line"), "#1f1f1f");
        assert_eq!(tok(&t, "accent"), "#ff0000");
        assert_eq!(tok(&t, "focus"), "#ffffff");
        assert_eq!(tok(&t, "scheme"), "dark");
    }

    #[test]
    fn custom_light_bg_swaps_white_accent_for_system_blue() {
        let mut cfg = Config::default();
        cfg.theme = "custom".into();
        cfg.custom_bg = "#FFFFFF".into();
        cfg.custom_panel = "#f4f4f4".into();
        cfg.custom_fg = "#111111".into();
        cfg.accent = "#ffffff".into();
        let t = theme_tokens(&cfg);
        for (k, v) in [
            ("bg", "#ffffff"),
            ("panel", "#f4f4f4"),
            ("strip", "#ffffff"),
            ("frame", "#ffffff"),
            ("omni", "#f4f4f4"),
            ("fg", "#111111"),
            ("line", "#dedede"),
            ("dim", "#7c7c7c"),
            ("hover", "rgba(17,17,17,0.08)"),
            ("press", "rgba(17,17,17,0.14)"),
            ("accent", "#0a84ff"),
            ("focus", "#0a84ff"),
            ("scheme", "light"),
        ] {
            assert_eq!(tok(&t, k), v, "custom light {k}");
        }

        cfg.custom_bg = "#101010".into();
        cfg.accent = "#ff8800".into();
        let d = theme_tokens(&cfg);
        assert_eq!(tok(&d, "scheme"), "dark");
        assert_eq!(tok(&d, "accent"), "#ff8800");
        assert_eq!(tok(&d, "focus"), "#ff8800");
    }

    #[test]
    fn light_preset_substitutes_only_white_accent() {
        let mut cfg = Config::default();
        cfg.theme = "light".into();
        let t = theme_tokens(&cfg);
        assert_eq!(tok(&t, "accent"), "#0a84ff");
        assert_eq!(tok(&t, "focus"), "#0a84ff");
        assert_eq!(tok(&t, "scheme"), "light");

        cfg.accent = "#0055ff".into();
        let t = theme_tokens(&cfg);
        assert_eq!(tok(&t, "accent"), "#0055ff");
        assert_eq!(tok(&t, "focus"), "#0055ff");
    }

    #[test]
    fn invalid_values_normalise_to_defaults() {
        let mut cfg = Config::default();
        cfg.theme = "custom".into();
        cfg.accent = "nope".into();
        cfg.custom_bg = "red".into();
        cfg.custom_panel = "#12".into();
        cfg.custom_fg = "#xxxxxx".into();
        let t = theme_tokens(&cfg);
        assert_eq!(tok(&t, "bg"), "#000000");
        assert_eq!(tok(&t, "panel"), "#0d0d0d");
        assert_eq!(tok(&t, "fg"), "#ffffff");
        assert_eq!(tok(&t, "accent"), "#ffffff");
        assert_eq!(tok(&t, "focus"), "#ffffff");
        assert_eq!(tok(&t, "scheme"), "dark");
    }
}
