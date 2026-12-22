//! Brave-style Shields backed by adblock-rust, the engine shipping inside
//! Brave. Network requests are decided by `Engine::check_network_request`;
//! cosmetic CSS comes from `url_cosmetic_resources` plus the DOM class/id
//! probe that feeds `hidden_class_id_selectors`.

use adblock::cosmetic_filter_cache::ProceduralOrActionFilter;
use adblock::lists::ParseOptions;
use adblock::request::Request;
use adblock::resources::Resource;
use adblock::{Engine, FilterSet};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use url::Url;

/// Ceiling on the generated stylesheet, so a hostile or broken list cannot
/// make the shell push megabytes of CSS through `EvaluateScript`.
const MAX_CSS_BYTES: usize = 512 * 1024;
/// Ceiling on hide selectors folded into the single `display:none` rule.
const MAX_SELECTORS: usize = 2048;
/// Ceiling on the scriptlet bundle pushed for one page.
const MAX_SCRIPT_BYTES: usize = 256 * 1024;

#[derive(Serialize, Deserialize, Clone)]
pub struct ShieldsConfig {
    #[serde(default = "d_true")]
    pub default_on: bool,
    #[serde(default)]
    pub disabled_hosts: Vec<String>,
}

fn d_true() -> bool {
    true
}

impl Default for ShieldsConfig {
    fn default() -> Self {
        Self {
            default_on: true,
            disabled_hosts: Vec::new(),
        }
    }
}

/// Result of one network decision: whether to block, the `$redirect` data URL
/// when blocked, and any `$removeparam` rewrite of the request URL.
#[derive(Clone, Debug, Default)]
pub struct NetDecision {
    pub blocked: bool,
    pub redirect: Option<String>,
    pub rewritten_url: Option<String>,
}

/// Filter-list texts embedded in the binary, in application order.
///
/// The curated `filters.txt` rides last so its exceptions and overrides win
/// over the bundled Brave / EasyList / uBlock lists when rules collide.
pub fn bundled_list_texts() -> Vec<&'static str> {
    vec![
        include_str!("lists/brave-firstparty.txt"),
        include_str!("lists/brave-firstparty-regional.txt"),
        include_str!("lists/brave-firstparty-cname.txt"),
        include_str!("lists/brave-specific.txt"),
        include_str!("lists/brave-cookie-specific.txt"),
        include_str!("lists/brave-unbreak.txt"),
        include_str!("lists/easylist.txt"),
        include_str!("lists/easyprivacy.txt"),
        include_str!("lists/ublock-filters.txt"),
        include_str!("filters.txt"),
    ]
}

/// adblock crate version in the cache key; keep in step with Cargo.toml
/// (pinned by `cache_version_key_matches_cargo_lock`).
const ADBLOCK_CRATE_VERSION: &str = "0.13.10";
/// Cache file layout: 8-byte magic, 8-byte source/version key, engine dat file.
const CACHE_MAGIC: &[u8; 8] = b"BRVSHDC1";
const CACHE_PREFIX_LEN: usize = CACHE_MAGIC.len() + 8;

/// FNV-1a over the adblock version and every source text, length-delimited so
/// boundaries and order both change the key.
fn cache_key(sources: &[&str]) -> [u8; 8] {
    fn eat(h: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    eat(&mut h, ADBLOCK_CRATE_VERSION.as_bytes());
    eat(&mut h, &(sources.len() as u64).to_le_bytes());
    for src in sources {
        eat(&mut h, &(src.len() as u64).to_le_bytes());
        eat(&mut h, src.as_bytes());
    }
    h.to_le_bytes()
}

/// Write to a sibling temp file and rename over `path`, so a crash mid-write
/// leaves the previous cache intact instead of a truncated file.
fn write_cache_atomically(path: &Path, key: &[u8; 8], payload: &[u8]) -> std::io::Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "tmp.{}.{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::File::create(&tmp)?;
    let written = file
        .write_all(CACHE_MAGIC)
        .and_then(|_| file.write_all(key))
        .and_then(|_| file.write_all(payload));
    drop(file);
    if let Err(err) = written.and_then(|_| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

pub struct Shields {
    engine: Engine,
    pub cfg: ShieldsConfig,
}

impl Shields {
    /// Same as the module-level [`bundled_list_texts`], for `Shields::...` callers.
    pub fn bundled_list_texts() -> Vec<&'static str> {
        bundled_list_texts()
    }

    pub fn new(cfg: ShieldsConfig, sources: &[&str]) -> Self {
        let mut set = FilterSet::new(false);
        for src in sources {
            set.add_filter_list((*src).to_string(), ParseOptions::default());
        }
        Self::finish(Engine::new_with_filter_set(set), cfg)
    }

    /// [`Shields::new`] backed by a serialized-engine cache at `cache_path`.
    /// The cache is reused only while the adblock crate version and every
    /// source text match; a missing, stale, or corrupt cache rebuilds and
    /// overwrites it atomically.
    pub fn new_cached(cfg: ShieldsConfig, sources: &[&str], cache_path: &Path) -> Shields {
        let key = cache_key(sources);
        if let Ok(bytes) = std::fs::read(cache_path) {
            if bytes.len() > CACHE_PREFIX_LEN
                && bytes.starts_with(CACHE_MAGIC)
                && bytes[CACHE_MAGIC.len()..CACHE_PREFIX_LEN] == key[..]
            {
                let mut engine = Engine::default();
                if engine.deserialize(&bytes[CACHE_PREFIX_LEN..]).is_ok() {
                    return Self::finish(engine, cfg);
                }
            }
        }

        let shields = Self::new(cfg, sources);
        let payload = shields.engine.serialize();
        if let Err(err) = write_cache_atomically(cache_path, &key, &payload) {
            eprintln!("Bravest: shields cache write failed: {err}");
        }
        shields
    }

    fn finish(mut engine: Engine, cfg: ShieldsConfig) -> Self {
        // The pack powers `$redirect` and `##+js(...)` lookups; a broken pack
        // leaves blocking and plain cosmetics working.
        match serde_json::from_str::<Vec<Resource>>(include_str!("resources.json")) {
            Ok(resources) => engine.use_resources(resources),
            Err(err) => eprintln!("Bravest: resources.json failed to parse: {err}"),
        }
        Self { engine, cfg }
    }

    pub fn host_of(url: &str) -> Option<String> {
        Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
    }

    pub fn is_enabled(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        if self
            .cfg
            .disabled_hosts
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")))
        {
            return false;
        }
        self.cfg.default_on
    }

    pub fn toggle_for(&mut self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        if self.is_enabled(&host) {
            self.cfg.disabled_hosts.push(host);
            false
        } else {
            self.cfg.disabled_hosts.retain(|h| *h != host);
            true
        }
    }

    fn matches(&self, url: &str, source: &str, kind: &str) -> bool {
        Request::new(url, source, kind, "GET")
            .map(|req| self.engine.check_network_request(&req).should_block())
            .unwrap_or(false)
    }

    /// Network block decision for a top-level URL.
    pub fn blocked_by(&self, url: &str) -> Option<String> {
        let host = Self::host_of(url)?;
        if !self.is_enabled(&host) {
            return None;
        }
        self.matches(url, url, "main_frame").then_some(host)
    }

    /// Network decision for a subresource requested by the document on
    /// `doc_host`, judged against `kind` (adblock resource type). Non-http(s)
    /// URLs and sites whose shields are off pass unchanged.
    pub fn decide_request(&self, doc_host: &str, url: &str, kind: &str) -> NetDecision {
        if !self.is_enabled(doc_host) {
            return NetDecision::default();
        }
        let Ok(parsed) = Url::parse(url) else {
            return NetDecision::default();
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return NetDecision::default();
        }
        let source = if doc_host.is_empty() {
            "https://localhost/".to_string()
        } else {
            format!("https://{doc_host}/")
        };
        let Ok(req) = Request::new(url, &source, kind, "GET") else {
            return NetDecision::default();
        };
        let res = self.engine.check_network_request(&req);
        let blocked = res.should_block();
        NetDecision {
            blocked,
            redirect: if blocked { res.redirect } else { None },
            rewritten_url: res.rewritten_url,
        }
    }

    /// Network block decision for a page subresource requested by the document
    /// on `doc_host`. Non-http(s) URLs and sites whose shields are off pass.
    #[cfg(test)]
    pub fn request_blocked(&self, doc_host: &str, url: &str) -> bool {
        self.decide_request(doc_host, url, "xmlhttprequest").blocked
    }

    /// Stylesheet for a page: URL-specific hide selectors, generic class/id
    /// selectors matched against the page's DOM tokens (unless `$generichide`),
    /// and procedural rules that are expressible as plain CSS (`:style(...)`).
    /// Empty when the URL is not http(s) or shields are off for its host.
    pub fn cosmetic_css(&self, page_url: &str, classes: &[String], ids: &[String]) -> String {
        let Ok(parsed) = Url::parse(page_url) else {
            return String::new();
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return String::new();
        }
        let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
            return String::new();
        };
        if !self.is_enabled(&host) {
            return String::new();
        }

        let res = self.engine.url_cosmetic_resources(page_url);

        let mut hide: Vec<String> = res.hide_selectors.into_iter().collect();
        if !res.generichide && (!classes.is_empty() || !ids.is_empty()) {
            hide.extend(
                self.engine
                    .hidden_class_id_selectors(classes, ids, &res.exceptions),
            );
        }
        hide.sort_unstable();
        hide.dedup();

        let mut css = String::new();
        const HIDE_SUFFIX: &str = "{display:none !important}";
        let mut joined = String::new();
        let mut taken = 0usize;
        for sel in &hide {
            if taken >= MAX_SELECTORS {
                break;
            }
            let add = sel.len() + usize::from(taken > 0);
            if joined.len() + add + HIDE_SUFFIX.len() > MAX_CSS_BYTES {
                break;
            }
            if taken > 0 {
                joined.push(',');
            }
            joined.push_str(sel);
            taken += 1;
        }
        if !joined.is_empty() {
            css.push_str(&joined);
            css.push_str(HIDE_SUFFIX);
        }

        let mut procedural: Vec<(String, String)> = Vec::new();
        for raw in &res.procedural_actions {
            if let Ok(filter) = serde_json::from_str::<ProceduralOrActionFilter>(raw) {
                if let Some(pair) = filter.as_css() {
                    if !pair.0.is_empty() && !pair.1.is_empty() {
                        procedural.push(pair);
                    }
                }
            }
        }
        procedural.sort_unstable();
        procedural.dedup();
        for (sel, style) in procedural {
            let rule_len = sel.len() + style.len() + 2;
            if css.len() + rule_len > MAX_CSS_BYTES {
                break;
            }
            css.push_str(&sel);
            css.push('{');
            css.push_str(&style);
            css.push('}');
        }

        css
    }

    /// Scriptlet JavaScript for a page, from `##+js(...)` rules resolved
    /// against the resource pack. Empty when the URL is not http(s), shields
    /// are off for its host, or the bundle exceeds the cap.
    pub fn injected_script(&self, page_url: &str) -> String {
        let Ok(parsed) = Url::parse(page_url) else {
            return String::new();
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return String::new();
        }
        let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
            return String::new();
        };
        if !self.is_enabled(&host) {
            return String::new();
        }
        let script = self.engine.url_cosmetic_resources(page_url).injected_script;
        if script.len() > MAX_SCRIPT_BYTES {
            return String::new();
        }
        script
    }

    pub fn init_script(&self) -> String {
        // The tab is rebuilt on every toggle, so baking the current shields
        // state in is how the page sees per-site on/off without an IPC round-trip.
        let config = json!({
            "default_on": self.cfg.default_on,
            "disabled_hosts": self.cfg.disabled_hosts,
        });
        let config = serde_json::to_string(&config).unwrap_or_else(|_| "{}".into());
        INIT_JS
            .replace("__CONFIG__", &config)
            .replace("__BRAVEST_VERSION__", env!("CARGO_PKG_VERSION"))
    }
}

const INIT_JS: &str = r#"(() => {
  // Browser chords are owned by PAGE_KEYS_JS (main.rs): it runs first, tags
  // every message with a sequence number so repeated chords still change the
  // title, and stops propagation. Keeping a second forwarder here only raced
  // it and overwrote the sequenced title with an unsequenced one.
  const S = __CONFIG__;
  // WebView2 hard-codes Microsoft Edge in navigator.userAgentData and no
  // browser argument changes it. Brave's build reports its own brand on top of
  // Chromium, so the Edge entry is dropped and Bravest is appended the same way.
  const UA_PLATFORM = /Mac/i.test(navigator.platform) ? 'macOS'
    : /Win/i.test(navigator.platform) ? 'Windows' : 'Linux';
  try {
    const ua = navigator.userAgentData;
    if (ua && Array.isArray(ua.brands)) {
      const chromium = ua.brands.find(b => /chromium/i.test(b.brand));
      const major = chromium ? chromium.version : '159';
      const brands = ua.brands
        .filter(b => !/edge/i.test(b.brand))
        .concat([{ brand: 'Bravest', version: '__BRAVEST_VERSION__' }]);
      const data = {
        brands,
        mobile: false,
        platform: UA_PLATFORM,
        getHighEntropyValues: (hints) => Promise.resolve({
          brands, mobile: false, platform: UA_PLATFORM,
          platformVersion: UA_PLATFORM === 'Windows' ? '10.0.0' : '',
          architecture: 'x86', bitness: '64', model: '', wow64: false,
          uaFullVersion: ua.uaFullVersion || (major + '.0.0.0'),
          fullVersionList: brands.map(b => ({ brand: b.brand, version: b.brand === 'Bravest' ? '__BRAVEST_VERSION__' : (major + '.0.0.0') })),
        }),
        toJSON: () => ({ brands, mobile: false, platform: UA_PLATFORM }),
      };
      Object.defineProperty(Navigator.prototype, 'userAgentData', {
        get: () => data, configurable: true,
      });
    }
  } catch (e) { /* older engine without client hints */ }
  window.bravest = { version: '__BRAVEST_VERSION__' };
  const host = location.hostname.toLowerCase();
  const disabled = (S.disabled_hosts || []).some(h => host === h || host.endsWith('.' + h));
  // Mirrors Shields::is_enabled: a listed host is off regardless of default_on.
  let enabled = !!S.default_on && !disabled;
  let css = '';
  let styleEl = null;

  const removeStyle = () => {
    if (styleEl) { styleEl.remove(); styleEl = null; }
  };
  const writeStyle = () => {
    if (!enabled || !css) return;
    if (styleEl && styleEl.isConnected) {
      if (styleEl.textContent !== css) styleEl.textContent = css;
      return;
    }
    const parent = document.head || document.documentElement;
    if (!parent) return;
    styleEl = document.createElement('style');
    styleEl.id = '__brave_shields';
    styleEl.textContent = css;
    parent.appendChild(styleEl);
  };
  window.__bravestApplyShields = function (next) {
    css = typeof next === 'string' ? next : '';
    if (!enabled) return;
    if (css) writeStyle(); else removeStyle();
  };
  window.__bravestSetShields = function (on) {
    enabled = !!on;
    if (enabled) { if (css) writeStyle(); } else { removeStyle(); }
  };
  window.__bravestShieldsGate = () => enabled;

  // The shell can replace <head>/<html> content; keep the stylesheet attached.
  let observing = false;
  const observe = () => {
    if (observing || !document.documentElement) return;
    observing = true;
    new MutationObserver(() => {
      if (enabled && css && !(styleEl && styleEl.isConnected)) writeStyle();
    }).observe(document.documentElement, { childList: true, subtree: true });
  };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', observe);
  else observe();

  // DOM class/id probe: generic cosmetic rules are keyed by the classes and
  // ids present on the page, so collect a bounded token set and hand it to the
  // shell over the title channel only when it actually changes.
  const MAX_ELEMENTS = 3000, MAX_CLASSES = 400, MAX_IDS = 200, MAX_TOKEN = 128;
  let lastSig = null;
  // WebView2 coalesces synchronous title writes (the shell queues chrome
  // titles 35 ms apart for the same reason), so restore on a later task and
  // keep the window open while the title still carries our payload.
  // Every title-channel writer goes through __bravestPost: it records the
  // page's real title, posts 'B'+JSON, and puts the real title back 80 ms
  // later. Without that restore the last chord payload stays in document.title;
  // the next shield probe captured it as the "real" title and restored it,
  // re-firing the same command (zoom echo loop).
  let ipcTimer = 0, ipcReal = '', ipcMsg = '';
  const currentRealTitle = () => {
    const cur = document.title;
    return (cur && cur.charAt(0) === 'B' && cur.charAt(1) === '{') ? ipcReal : cur;
  };
  window.__bravestPost = (payload) => {
    let msg;
    try { msg = 'B' + JSON.stringify(payload); } catch (_) { return; }
    if (!ipcTimer) ipcReal = currentRealTitle();
    else clearTimeout(ipcTimer);
    ipcMsg = msg;
    document.title = msg;
    ipcTimer = setTimeout(() => {
      ipcTimer = 0;
      if (document.title === ipcMsg) document.title = ipcReal;
    }, 80);
  };
  const sendIpc = window.__bravestPost;
  const probe = () => {
    if (!document.documentElement) return;
    const els = document.getElementsByTagName('*');
    const classes = new Set();
    const ids = new Set();
    const limit = Math.min(els.length, MAX_ELEMENTS);
    for (let i = 0; i < limit; i++) {
      const el = els[i];
      if (!el) continue;
      if (ids.size < MAX_IDS) {
        const id = el.id;
        if (id && id !== '__brave_shields' && id.length <= MAX_TOKEN) ids.add(id);
      }
      if (classes.size < MAX_CLASSES && el.classList) {
        const cl = el.classList;
        for (let j = 0; j < cl.length && classes.size < MAX_CLASSES; j++) {
          const c = cl[j];
          if (c && c.length <= MAX_TOKEN) classes.add(c);
        }
      }
      if (classes.size >= MAX_CLASSES && ids.size >= MAX_IDS) break;
    }
    const c = [...classes].sort();
    const id = [...ids].sort();
    const sig = JSON.stringify(c) + '|' + JSON.stringify(id);
    if (sig === lastSig) return;
    lastSig = sig;
    sendIpc({ cmd: 'shield_cosm', c, i: id });
  };
  let probeTimer = 0;
  const scheduleProbe = () => {
    if (probeTimer) return;
    probeTimer = setTimeout(() => { probeTimer = 0; probe(); }, 250);
  };
  const startProbe = () => {
    probe();
    if (!document.documentElement) return;
    new MutationObserver(scheduleProbe).observe(document.documentElement, {
      childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'id'],
    });
  };
  if (document.readyState === 'loading') {
    addEventListener('DOMContentLoaded', startProbe);
  } else {
    startProbe();
  }
  addEventListener('load', () => scheduleProbe(), { once: true });
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn shields() -> Shields {
        Shields::new(ShieldsConfig::default(), &[include_str!("filters.txt")])
    }

    fn toks(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    // Pins the wiring to adblock's Engine: a listed ad host must block, a plain
    // site must not, and an `@@` exception must stay unblocked. If the lists
    // ever stop reaching the engine these fail instead of silently doing nothing.
    #[test]
    fn engine_blocks_listed_hosts_and_allows_the_rest() {
        let s = shields();
        assert_eq!(
            s.blocked_by("https://doubleclick.net/").as_deref(),
            Some("doubleclick.net")
        );
        assert_eq!(
            s.blocked_by("https://www.googletagmanager.com/gtm.js")
                .as_deref(),
            Some("www.googletagmanager.com")
        );
        assert_eq!(s.blocked_by("https://example.com/"), None);
        assert_eq!(s.blocked_by("https://github.com/"), None);
    }

    #[test]
    fn per_site_toggle_unblocks() {
        let mut s = shields();
        s.toggle_for("doubleclick.net");
        assert_eq!(s.blocked_by("https://doubleclick.net/"), None);
    }

    #[test]
    fn request_blocked_matches_subresources_and_site_state() {
        let mut s = shields();
        assert!(s.request_blocked("news.example", "https://doubleclick.net/ad.js"));
        assert!(s.request_blocked("news.example", "https://www.googletagmanager.com/gtm.js"));
        assert!(!s.request_blocked("news.example", "https://example.com/app.js"));
        assert!(!s.request_blocked("news.example", "data:text/javascript,1"));
        assert!(!s.request_blocked("news.example", "wss://doubleclick.net/socket"));
        assert!(!s.request_blocked("news.example", "https://cdn.jsdelivr.net/npm/x.js"));
        s.toggle_for("news.example");
        assert!(!s.request_blocked("news.example", "https://doubleclick.net/ad.js"));
    }

    // An `@@` exception has to beat a block rule that also matches the URL:
    // github.com is allowlisted, /analytics.js is a plain contains-rule.
    #[test]
    fn allow_exceptions_beat_block_rules() {
        let s = shields();
        assert!(s.request_blocked("news.example", "https://news.example/js/analytics.js"));
        assert!(!s.request_blocked("news.example", "https://github.com/js/analytics.js"));
    }

    // Shields off for a document host passes every subresource, and the switch
    // is per host: a sibling site keeps its blocking.
    #[test]
    fn disabled_document_host_passes_everything() {
        let mut s = shields();
        s.toggle_for("news.example");
        assert!(!s.request_blocked("news.example", "https://doubleclick.net/ad.js"));
        assert!(!s.request_blocked("m.news.example", "https://doubleclick.net/ad.js"));
        assert!(s.request_blocked("other.example", "https://doubleclick.net/ad.js"));
    }

    #[test]
    fn cosmetic_css_is_host_specific() {
        let s = shields();
        let fb = s.cosmetic_css("https://facebook.com/feed", &[], &[]);
        assert!(fb.contains(r#"[data-pagelet^="FeedUnit_0"]"#), "{fb}");
        let other = s.cosmetic_css("https://example.com/", &[], &[]);
        assert!(
            !other.contains(r#"[data-pagelet^="FeedUnit_0"]"#),
            "{other}"
        );
        let yt = s.cosmetic_css("https://youtube.com/watch?v=1", &[], &[]);
        assert!(yt.contains(".video-ads"), "{yt}");
        assert!(yt.contains("ytd-ad-slot-renderer"), "{yt}");
        let empty = s.cosmetic_css("about:blank", &[], &[]);
        assert!(empty.is_empty(), "{empty}");
    }

    #[test]
    fn generic_class_and_id_selectors_respect_generichide() {
        let s = Shields::new(
            ShieldsConfig::default(),
            &[
                "##.ad-banner",
                "###banner-id",
                "@@||example.com^$generichide",
            ],
        );
        let css = s.cosmetic_css(
            "https://other.example/",
            &toks(&["ad-banner"]),
            &toks(&["banner-id"]),
        );
        assert!(css.contains(".ad-banner"), "{css}");
        assert!(css.contains("#banner-id"), "{css}");

        let generic_off = s.cosmetic_css(
            "https://example.com/",
            &toks(&["ad-banner"]),
            &toks(&["banner-id"]),
        );
        assert!(
            !generic_off.contains(".ad-banner") && !generic_off.contains("#banner-id"),
            "{generic_off}"
        );
    }

    #[test]
    fn disabled_site_gets_empty_cosmetic_css() {
        let mut s = shields();
        s.toggle_for("facebook.com");
        assert!(
            s.cosmetic_css("https://facebook.com/feed", &[], &[])
                .is_empty()
        );
        assert!(!s.cosmetic_css("https://example.com/", &[], &[]).is_empty());
    }

    #[test]
    fn procedural_style_filters_become_css() {
        let s = Shields::new(
            ShieldsConfig::default(),
            &[
                "example.com##.promo:style(color: red)",
                "example.com##.promo:has-text(Ad)",
            ],
        );
        let css = s.cosmetic_css("https://example.com/", &[], &[]);
        assert!(css.contains(".promo{"), "{css}");
        assert!(css.contains("color: red"), "{css}");
        assert!(!css.contains("has-text"), "{css}");
        assert!(!css.contains("display:none"), "{css}");
    }

    #[test]
    fn invalid_selectors_are_rejected() {
        let s = Shields::new(
            ShieldsConfig::default(),
            &["example.com##.bad[", "##.also-bad["],
        );
        let css = s.cosmetic_css("https://example.com/", &toks(&["also-bad"]), &[]);
        assert!(!css.contains(".bad["), "{css}");
        assert!(css.is_empty(), "{css}");
    }

    #[test]
    fn scriptlet_rules_resolve_through_resource_pack() {
        let mut s = Shields::new(
            ShieldsConfig::default(),
            &["example.com##+js(set-constant, adsEnabled, false)"],
        );
        let js = s.injected_script("https://example.com/");
        assert!(js.contains("function setConstant"), "{js}");
        assert!(
            js.contains("setConstant(\"adsEnabled\", \"false\")"),
            "{js}"
        );
        assert!(s.injected_script("https://other.example/").is_empty());
        s.toggle_for("example.com");
        assert!(s.injected_script("https://example.com/").is_empty());
    }

    #[test]
    fn redirect_rules_produce_data_urls_for_the_matching_kind() {
        let s = Shields::new(
            ShieldsConfig::default(),
            &["||example.com/ad.js$script,redirect=noopjs"],
        );
        let dec = s.decide_request("news.example", "https://example.com/ad.js", "script");
        assert!(dec.blocked, "{dec:?}");
        let redirect = dec.redirect.expect("redirect data url");
        assert!(
            redirect.starts_with("data:application/javascript;base64,"),
            "{redirect}"
        );
        let other = s.decide_request(
            "news.example",
            "https://example.com/ad.js",
            "xmlhttprequest",
        );
        assert!(!other.blocked && other.redirect.is_none(), "{other:?}");
    }

    #[test]
    fn removeparam_rule_rewrites_url() {
        let s = Shields::new(
            ShieldsConfig::default(),
            &["||example.com^$removeparam=utm_source"],
        );
        let dec = s.decide_request(
            "example.com",
            "https://example.com/page?utm_source=news&keep=1",
            "xmlhttprequest",
        );
        assert_eq!(
            dec.rewritten_url.as_deref(),
            Some("https://example.com/page?keep=1"),
            "{dec:?}"
        );
    }

    #[test]
    fn bundled_lists_are_embedded_and_total_over_5mb() {
        let texts = bundled_list_texts();
        assert_eq!(texts.len(), 10);
        let total: usize = texts.iter().map(|t| t.len()).sum();
        assert!(total > 5_000_000, "total bytes {total}");
        assert_eq!(texts.last(), Some(&include_str!("filters.txt")));
        assert_eq!(Shields::bundled_list_texts().len(), 10);
    }

    #[test]
    fn bundled_lists_block_ads_and_leave_benign_sites_alone() {
        let s = Shields::new(ShieldsConfig::default(), &bundled_list_texts());
        assert!(s.request_blocked(
            "news.example",
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js"
        ));
        assert!(s.request_blocked("news.example", "https://doubleclick.net/ads.js"));
        // Only the downloaded EasyList covers this host; filters.txt has no rule for it.
        assert!(s.request_blocked("news.example", "https://adsafeprotected.com/ads.js"));
        assert!(!s.request_blocked("news.example", "https://example.com/"));
        assert_eq!(s.blocked_by("https://example.com/"), None);
    }

    #[test]
    fn cache_version_key_matches_cargo_lock() {
        // Git checks out Cargo.lock with CRLF on Windows runners, so normalise
        // before matching; the needle is written with plain newlines.
        let lock = include_str!("../../../Cargo.lock").replace("\r\n", "\n");
        let needle = format!("name = \"adblock\"\nversion = \"{ADBLOCK_CRATE_VERSION}\"");
        assert!(
            lock.contains(&needle),
            "ADBLOCK_CRATE_VERSION must match the resolved adblock version in Cargo.lock"
        );
    }

    #[test]
    fn cached_engine_round_trips_and_rebuilds_stale_or_corrupt_cache() {
        let dir = std::env::temp_dir().join(format!(
            "bravest-shields-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let path = dir.join("shields-cache.bin");
        let cfg = || ShieldsConfig {
            default_on: true,
            disabled_hosts: vec!["off.example".into()],
        };
        let sources = [
            "||ads.example^",
            "||example.com/ads.js$script,redirect=noopjs",
            "example.com##+js(set-constant, adsEnabled, false)",
            "##.ad-banner",
        ];
        let key_of = |srcs: &[&str]| -> Vec<u8> { cache_key(srcs).to_vec() };

        let plain = Shields::new(cfg(), &sources);
        let cold = Shields::new_cached(cfg(), &sources, &path);
        let cache = std::fs::read(&path).expect("cold call writes the cache");
        assert!(cache.starts_with(CACHE_MAGIC));
        assert_eq!(
            cache[CACHE_MAGIC.len()..CACHE_PREFIX_LEN],
            key_of(&sources)[..]
        );

        let warm = Shields::new_cached(cfg(), &sources, &path);
        assert_eq!(std::fs::read(&path).expect("warm cache"), cache);

        // Matching header but undecodable payload must fall back to a rebuild.
        let mut junk = Vec::from(*CACHE_MAGIC);
        junk.extend_from_slice(&cache_key(&sources));
        junk.extend_from_slice(b"not a flatbuffer");
        std::fs::write(&path, &junk).unwrap();
        let repaired = Shields::new_cached(cfg(), &sources, &path);
        let fixed = std::fs::read(&path).expect("repaired cache");
        assert!(fixed.starts_with(CACHE_MAGIC) && fixed.len() > CACHE_PREFIX_LEN);
        assert_eq!(
            fixed[CACHE_MAGIC.len()..CACHE_PREFIX_LEN],
            key_of(&sources)[..]
        );

        // Changed list text invalidates the key and rewrites the cache.
        let changed = ["||more-ads.example^"];
        let changed_engine = Shields::new_cached(cfg(), &changed, &path);
        assert!(changed_engine.request_blocked("news.example", "https://more-ads.example/x.js"));
        assert!(!changed_engine.request_blocked("news.example", "https://ads.example/x.js"));
        let rewritten = std::fs::read(&path).expect("rewritten cache");
        assert_eq!(
            rewritten[CACHE_MAGIC.len()..CACHE_PREFIX_LEN],
            key_of(&changed)[..]
        );

        // Switching back rebuilds again rather than reusing the changed cache.
        let back = Shields::new_cached(cfg(), &sources, &path);
        assert!(back.request_blocked("news.example", "https://ads.example/x.js"));
        let restored = std::fs::read(&path).expect("restored cache");
        assert_eq!(
            restored[CACHE_MAGIC.len()..CACHE_PREFIX_LEN],
            key_of(&sources)[..]
        );

        for s in [&plain, &cold, &warm, &repaired, &back] {
            assert!(s.request_blocked("news.example", "https://ads.example/x.js"));
            assert!(!s.request_blocked("news.example", "https://example.com/"));
            assert!(!s.request_blocked("off.example", "https://ads.example/x.js"));
            assert_eq!(s.cfg.disabled_hosts, vec!["off.example".to_string()]);
            let dec = s.decide_request("news.example", "https://example.com/ads.js", "script");
            assert!(dec.blocked, "{dec:?}");
            assert!(
                dec.redirect
                    .as_deref()
                    .unwrap_or("")
                    .starts_with("data:application/javascript;base64,"),
                "{dec:?}"
            );
            assert!(
                s.injected_script("https://example.com/")
                    .contains("setConstant")
            );
            assert!(
                s.cosmetic_css("https://example.com/", &toks(&["ad-banner"]), &[])
                    .contains(".ad-banner")
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn disabled_document_host_gets_no_scriptlet_or_rewrite() {
        let mut s = Shields::new(
            ShieldsConfig::default(),
            &[
                "example.com##+js(set-constant, adsEnabled, false)",
                "||example.com^$removeparam=utm_source",
            ],
        );
        s.toggle_for("example.com");
        let page = "https://example.com/page?utm_source=news";
        assert!(s.injected_script(page).is_empty());
        let dec = s.decide_request("example.com", page, "xmlhttprequest");
        assert!(!dec.blocked, "{dec:?}");
        assert!(
            dec.redirect.is_none() && dec.rewritten_url.is_none(),
            "{dec:?}"
        );
    }
}
