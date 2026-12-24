//! `!bang` shortcuts: the DuckDuckGo-style prefix that routes a search to a
//! specific site. `!g rust async` opens Google for "rust async"; a bare `!gh`
//! opens GitHub's homepage. Unknown bangs return `None` so the shell's normal
//! host / search resolution takes over.
//!
//! Platform-independent so the desktop, Android and iOS shells share one
//! table. Query encoding is RFC 3986 percent-encoding with `%20` for spaces
//! (not `+`) so the same URL works whether the target reads a query string or
//! treats the space literally.

struct Bang {
    name: &'static str,
    /// Prefix for a non-empty query; the encoded query is appended directly.
    search: &'static str,
    /// Where the bang lands when there is no query.
    home: &'static str,
}

const BANGS: &[Bang] = &[
    Bang {
        name: "g",
        search: "https://www.google.com/search?q=",
        home: "https://www.google.com/",
    },
    Bang {
        name: "google",
        search: "https://www.google.com/search?q=",
        home: "https://www.google.com/",
    },
    Bang {
        name: "ddg",
        search: "https://duckduckgo.com/?q=",
        home: "https://duckduckgo.com/",
    },
    Bang {
        name: "b",
        search: "https://www.bing.com/search?q=",
        home: "https://www.bing.com/",
    },
    Bang {
        name: "gh",
        search: "https://github.com/search?q=",
        home: "https://github.com/",
    },
    Bang {
        name: "yt",
        search: "https://www.youtube.com/results?search_query=",
        home: "https://www.youtube.com/",
    },
    Bang {
        name: "w",
        search: "https://en.wikipedia.org/w/index.php?search=",
        home: "https://en.wikipedia.org/",
    },
    Bang {
        name: "wiki",
        search: "https://en.wikipedia.org/w/index.php?search=",
        home: "https://en.wikipedia.org/",
    },
    Bang {
        name: "r",
        search: "https://www.reddit.com/search/?q=",
        home: "https://www.reddit.com/",
    },
    Bang {
        name: "so",
        search: "https://stackoverflow.com/search?q=",
        home: "https://stackoverflow.com/",
    },
    Bang {
        name: "npm",
        search: "https://www.npmjs.com/search?q=",
        home: "https://www.npmjs.com/",
    },
    Bang {
        name: "crates",
        search: "https://crates.io/search?q=",
        home: "https://crates.io/",
    },
    Bang {
        name: "maps",
        search: "https://www.google.com/maps/search/?api=1&query=",
        home: "https://www.google.com/maps",
    },
    Bang {
        name: "image",
        search: "https://www.google.com/search?tbm=isch&q=",
        home: "https://www.google.com/imghp",
    },
    Bang {
        name: "images",
        search: "https://www.google.com/search?tbm=isch&q=",
        home: "https://www.google.com/imghp",
    },
];

/// Resolve a trimmed address-bar string that starts with `!`. Returns `None`
/// when the input is not a bang, the name is unknown, or the name is empty.
pub fn bang_url(input: &str) -> Option<String> {
    let rest = input.trim().strip_prefix('!')?;
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let (name, query) = rest.split_at(end);
    if name.is_empty() {
        return None;
    }
    let name = name.to_ascii_lowercase();
    let bang = BANGS.iter().find(|b| b.name == name)?;
    let query = query.trim();
    if query.is_empty() {
        Some(bang.home.to_string())
    } else {
        Some(format!("{}{}", bang.search, encode_query(query)))
    }
}

/// RFC 3986 unreserved characters pass through; every other UTF-8 byte is
/// `%XX`. Space becomes `%20`.
fn encode_query(q: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(q.len());
    for &b in q.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_bang_searches_with_percent_encoded_query() {
        assert_eq!(
            bang_url("!g rust & go").as_deref(),
            Some("https://www.google.com/search?q=rust%20%26%20go")
        );
        assert_eq!(
            bang_url("!w café").as_deref(),
            Some("https://en.wikipedia.org/w/index.php?search=caf%C3%A9")
        );
        assert_eq!(
            bang_url("!yt lofi hip hop").as_deref(),
            Some("https://www.youtube.com/results?search_query=lofi%20hip%20hop")
        );
        assert_eq!(
            bang_url("!maps 10.5736, 100.1234").as_deref(),
            Some("https://www.google.com/maps/search/?api=1&query=10.5736%2C%20100.1234")
        );
    }

    #[test]
    fn bare_bang_opens_the_site_home() {
        assert_eq!(bang_url("!g").as_deref(), Some("https://www.google.com/"));
        assert_eq!(bang_url("!gh").as_deref(), Some("https://github.com/"));
        assert_eq!(
            bang_url("!maps").as_deref(),
            Some("https://www.google.com/maps")
        );
        assert_eq!(
            bang_url("!image").as_deref(),
            Some("https://www.google.com/imghp")
        );
        assert_eq!(
            bang_url("!g   ").as_deref(),
            Some("https://www.google.com/")
        );
    }

    #[test]
    fn bang_names_are_case_insensitive() {
        assert_eq!(
            bang_url("!G foo").as_deref(),
            Some("https://www.google.com/search?q=foo")
        );
        assert_eq!(
            bang_url("!Wiki foo").as_deref(),
            Some("https://en.wikipedia.org/w/index.php?search=foo")
        );
        assert_eq!(
            bang_url("!IMAGE").as_deref(),
            Some("https://www.google.com/imghp")
        );
    }

    #[test]
    fn non_bangs_and_unknown_names_return_none() {
        assert_eq!(bang_url("!zzz hello"), None);
        assert_eq!(bang_url("g foo"), None);
        assert_eq!(bang_url("! g foo"), None);
        assert_eq!(bang_url("!"), None);
        assert_eq!(bang_url("  !  "), None);
        assert_eq!(bang_url(""), None);
    }
}
