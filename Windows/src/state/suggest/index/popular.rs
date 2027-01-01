//! Hand-picked website roots. No ranking service, network requests or writes
//! to the history file. Build and validate the small catalog on first use.
use super::{store, Candidate, Kind};
use std::{collections::HashSet, sync::OnceLock};

// Label, destination host and lowercase alternative names. Prefixes of the
// label and host are automatic. Short aliases such as "fb" also match exactly.
type Entry = (&'static str, &'static str, &'static [&'static str]);
const SITES: &[Entry] = &[
    (
        "Facebook",
        "facebook.com",
        &["fb", "fb.com", "面書", "臉書", "脸书"],
    ),
    ("X", "x.com", &["twitter", "twitter.com", "推特"]),
    ("Instagram", "instagram.com", &["ig"]),
    ("YouTube", "www.youtube.com", &["yt"]),
    ("WhatsApp Web", "web.whatsapp.com", &["whatsapp.com", "wa"]),
    ("Messenger", "messenger.com", &["facebook messenger"]),
    ("Threads", "threads.com", &["threads.net"]),
    ("TikTok", "www.tiktok.com", &[]),
    ("Reddit", "reddit.com", &[]),
    ("Discord", "discord.com", &[]),
    ("Telegram Web", "web.telegram.org", &["telegram.org", "tg"]),
    ("LinkedIn", "www.linkedin.com", &[]),
    ("Pinterest", "www.pinterest.com", &[]),
    ("Snapchat", "www.snapchat.com", &[]),
    ("Gmail", "mail.google.com", &["gmail.com", "google mail"]),
    ("Outlook", "outlook.live.com", &["outlook.com", "hotmail"]),
    (
        "Google Maps",
        "maps.google.com",
        &["maps", "google 地圖", "谷歌地圖"],
    ),
    ("Google Drive", "drive.google.com", &["drive", "雲端硬碟"]),
    ("Google Docs", "docs.google.com", &["docs", "google 文件"]),
    (
        "Google Translate",
        "translate.google.com",
        &["translate", "翻譯", "翻译"],
    ),
    (
        "Google Calendar",
        "calendar.google.com",
        &["calendar", "日曆"],
    ),
    ("Yahoo", "www.yahoo.com", &["雅虎"]),
    (
        "Wikipedia",
        "en.wikipedia.org",
        &["wikipedia.org", "維基百科", "维基百科"],
    ),
    ("GitHub", "github.com", &["gh"]),
    ("Stack Overflow", "stackoverflow.com", &[]),
    ("ChatGPT", "chatgpt.com", &["gpt", "chat.openai.com"]),
    ("Gemini", "gemini.google.com", &["google gemini"]),
    ("Claude", "claude.ai", &[]),
    ("Microsoft", "www.microsoft.com", &[]),
    ("Apple", "www.apple.com", &["蘋果"]),
    ("iCloud", "www.icloud.com", &[]),
    ("Notion", "www.notion.so", &[]),
    ("Canva", "www.canva.com", &[]),
    ("Netflix", "www.netflix.com", &[]),
    ("Spotify", "open.spotify.com", &["spotify.com"]),
    ("Twitch", "www.twitch.tv", &[]),
    ("YouTube Music", "music.youtube.com", &["yt music"]),
    ("Steam", "store.steampowered.com", &["steampowered.com"]),
    ("Amazon", "www.amazon.com", &["亞馬遜", "亚马逊"]),
    ("eBay", "www.ebay.com", &[]),
    ("LIHKG", "lihkg.com", &["連登", "连登"]),
    ("HK01", "www.hk01.com", &["01"]),
    (
        "Hong Kong Observatory",
        "www.hko.gov.hk",
        &["hko", "天文台"],
    ),
    ("HKTVmall", "www.hktvmall.com", &[]),
    ("Carousell HK", "www.carousell.com.hk", &[]),
    ("Taobao", "www.taobao.com", &["淘寶", "淘宝"]),
    (
        "Bilibili",
        "www.bilibili.com",
        &["嗶哩嗶哩", "哔哩哔哩", "b站"],
    ),
    (
        "小紅書",
        "www.xiaohongshu.com",
        &["小红书", "xhs", "rednote"],
    ),
    ("Weibo", "weibo.com", &["微博"]),
    ("Baidu", "www.baidu.com", &["百度"]),
];

pub(super) struct Site {
    pub candidate: Candidate,
    pub alternate: Option<[u8; 32]>,
    host: &'static str,
    label: String,
    aliases: &'static [&'static str],
}

impl Site {
    fn new(&(title, host, aliases): &Entry) -> Self {
        let url = format!("https://{host}/");
        let candidate = Candidate::new(&url, title, Kind::Popular, 0, 0)
            .expect("built-in sites must have valid public HTTPS roots");
        // These IDs are solely for matching existing entries. Never rewrite
        // a user's destination, merge subpages or infer a new navigation URL.
        let alternate = match host.strip_prefix("www.") {
            Some(root) => Some(store::key(&format!("https://{root}/"))),
            None if matches!(
                host,
                "facebook.com"
                    | "instagram.com"
                    | "messenger.com"
                    | "threads.com"
                    | "reddit.com"
                    | "x.com"
            ) =>
            {
                Some(store::key(&format!("https://www.{host}/")))
            }
            _ => None,
        };
        Self {
            candidate,
            alternate,
            host: super::bare(host),
            label: title.to_lowercase(),
            aliases,
        }
    }

    fn score(&self, query: &str) -> Option<u8> {
        if query == self.host || query == self.label || self.aliases.contains(&query) {
            return Some(9);
        }
        if self.host.starts_with(query) {
            return Some(7);
        }
        if self.label.starts_with(query)
            || (query.len() >= 2 && self.aliases.iter().any(|a| a.starts_with(query)))
        {
            return Some(6);
        }
        None
    }
}

pub(super) fn catalog() -> &'static [Site] {
    static INDEX: OnceLock<Vec<Site>> = OnceLock::new();
    INDEX.get_or_init(|| SITES.iter().map(Site::new).collect())
}

pub(super) fn hits<'a>(
    query: &'a str,
    hidden: &'a HashSet<[u8; 32]>,
) -> impl Iterator<Item = (&'static Site, u8)> + 'a {
    catalog().iter().filter_map(move |site| {
        let score = site.score(query)?;
        if hidden.contains(&site.candidate.id)
            || site.alternate.is_some_and(|id| hidden.contains(&id))
        {
            return None;
        }
        Some((site, score))
    })
}

#[cfg(test)]
#[test]
fn approved_roots_are_unique_and_have_no_extra_components() {
    let mut keys = HashSet::new();
    let mut names = HashSet::new();
    assert_eq!(catalog().len(), 50);
    for site in catalog() {
        let row = &site.candidate.row;
        assert_eq!(row.url, format!("https://{}/", row.display));
        assert!(store::allowed(&row.url));
        assert_eq!(row.kind, Kind::Popular);
        assert!(keys.insert(site.candidate.id));
        if let Some(other) = site.alternate {
            assert!(keys.insert(other));
        }
        for word in std::iter::once(site.label.as_str()).chain(site.aliases.iter().copied()) {
            assert!(!word.is_empty() && word == word.trim().to_lowercase());
            assert!(names.insert(word), "ambiguous name {word}");
            assert_eq!(site.score(word), Some(9));
        }
        assert_eq!(site.score(site.host), Some(9));
    }
}
