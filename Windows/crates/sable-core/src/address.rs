//! Address-bar resolution, storage boundaries and home shortcuts.
use serde::{Deserialize, Serialize};
use url::Url;

pub fn display_control(c: char) -> bool {
    c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

// The shared library and archive use the same limit as the Android format.
// Allow longer redirects and signed requests while the tab is live.
pub const MAX_ADDRESS: usize = 65_536;
pub fn web(url: &str) -> bool {
    url.len() <= 4096 && navigable(url)
}
pub fn navigable(url: &str) -> bool {
    if url.len() > MAX_ADDRESS
        || url
            .chars()
            .any(|c| display_control(c) || c.is_whitespace() || c == '\\')
    {
        return false;
    }
    let prefix = url.to_ascii_lowercase();
    if !(prefix.starts_with("https://") || prefix.starts_with("http://")) {
        return false;
    }
    let authority = url
        .split_once("://")
        .map(|x| x.1.split(['/', '?', '#']).next().unwrap_or(""))
        .unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    Url::parse(url).is_ok_and(|u| u.has_host() && u.username().is_empty() && u.password().is_none())
}
// Keep common sign-in and reset links out of imports and pop-up snapshots. This is
// a filter, not a guarantee that an ordinary address contains no private data.
pub fn sensitive(address: &str) -> bool {
    let Ok(url) = url::Url::parse(address) else {
        return true;
    };
    let sensitive_key = |key: &str| {
        matches!(
            key.to_ascii_lowercase().as_str(),
            "access_token"
                | "id_token"
                | "refresh_token"
                | "token"
                | "auth_token"
                | "code"
                | "otp"
                | "sessionid"
                | "session_id"
                | "authorization"
                | "password"
                | "passwd"
                | "passcode"
                | "client_secret"
                | "api_key"
                | "apikey"
                | "x-amz-signature"
                | "x-goog-signature"
                | "signature"
                | "jwt"
        )
    };
    if url.query_pairs().any(|(key, _)| sensitive_key(&key)) {
        return true;
    }
    if let Some(fragment) = url.fragment() {
        let params = fragment.split_once('?').map_or(fragment, |(_, q)| q);
        if url::form_urlencoded::parse(params.as_bytes()).any(|(key, _)| sensitive_key(&key)) {
            return true;
        }
    }
    let path = url.path().to_ascii_lowercase().replace('_', "-");
    path.split('/').any(|s| {
        matches!(
            s,
            "reset-password"
                | "password-reset"
                | "resetpassword"
                | "passwordreset"
                | "magic-link"
                | "magiclink"
        )
    }) || ["/auth/callback", "/oauth/callback", "/oauth2/callback"]
        .iter()
        .any(|part| path.contains(part))
}
pub fn clean_title(title: &str) -> String {
    title
        .chars()
        .filter(|&c| !display_control(c))
        .take(200)
        .collect()
}
pub fn host(address: &str) -> String {
    Url::parse(address)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Search {
    #[default]
    Google,
    DuckDuckGo,
    Bing,
    Brave,
}
impl Search {
    pub const ALL: [Self; 4] = [Self::Google, Self::DuckDuckGo, Self::Bing, Self::Brave];
    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Bing => "Bing",
            Self::Brave => "Brave Search",
        }
    }
    pub fn base(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Bing => "https://www.bing.com/search",
            Self::Brave => "https://search.brave.com/search",
        }
    }
    pub fn address(self, input: &str) -> Result<String, String> {
        resolve(input, Some(self))
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct HomeSite {
    pub title: String,
    pub url: String,
}
impl HomeSite {
    pub fn from_address(value: &str) -> Result<Self, String> {
        let url = resolve(value, None)?;
        let title = host(&url).trim_start_matches("www.").to_string();
        Ok(Self { title, url })
    }
    pub fn named(mut self, name: &str) -> Self {
        self.title = clean_title(name.trim()).chars().take(48).collect();
        if self.title.is_empty() {
            self.title = host(&self.url).trim_start_matches("www.").to_owned();
        }
        self
    }
}
fn resolve(input: &str, search: Option<Search>) -> Result<String, String> {
    let s = input.trim();
    if s.is_empty() || s.len() > MAX_ADDRESS || s.chars().any(display_control) {
        return Err("Enter a web address or search.".into());
    }
    let lower = s.to_ascii_lowercase();
    let local = lower.starts_with("localhost:")
        || lower.starts_with("127.0.0.1:")
        || lower.starts_with("[::1]:")
        || lower == "localhost";
    let first_part = s.split(['/', '?', '#']).next().unwrap_or("");
    let candidate = if lower.starts_with("http://") || lower.starts_with("https://") {
        s.to_string()
    } else if local {
        format!("http://{s}")
    } else if !s.contains(char::is_whitespace) && first_part.contains('.') && !s.contains("://") {
        format!("https://{s}")
    } else if s.contains("://")
        || s.starts_with(['\\', '/'])
        || (!first_part.contains(' ') && first_part.contains(':'))
    {
        return Err("Only HTTP and HTTPS links are supported.".into());
    } else {
        let engine = search.ok_or("Enter a website, for example example.com.")?;
        Url::parse_with_params(engine.base(), [("q", s)])
            .unwrap()
            .into()
    };
    let normalized = Url::parse(&candidate)
        .map_err(|_| "Invalid address")?
        .to_string();
    if !navigable(&normalized) || (search.is_none() && !web(&normalized)) {
        return Err("Use a web link without embedded credentials.".into());
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let address = |s: &str| Search::default().address(s);
        assert_eq!(address("example.com/a").unwrap(), "https://example.com/a");
        assert_eq!(
            address("localhost:5123/demo").unwrap(),
            "http://localhost:5123/demo"
        );
        for s in [
            "javascript:alert(1)",
            "file:///C:/",
            "data:text/html,X",
            "https://a:b@bad.example",
            "--debug=1://a",
        ] {
            assert!(address(s).is_err(), "{s}");
        }
        assert!(address("輕量 瀏覽器")
            .unwrap()
            .starts_with("https://www.google.com/search?q="));
    }
    #[test]
    fn signed_redirects_can_navigate_without_expanding_the_library_format() {
        let signed = format!("https://example.org/next?signature={}", "a".repeat(5120));
        assert!(navigable(&signed));
        assert_eq!(Search::default().address(&signed).unwrap(), signed);
        assert!(sensitive(&signed));
        assert!(!web(&signed));
        assert!(!navigable(&format!(
            "https://example.org/{}",
            "a".repeat(MAX_ADDRESS)
        )));
    }
}
