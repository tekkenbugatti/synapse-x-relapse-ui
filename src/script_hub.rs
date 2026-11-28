//! rscripts.net script hub client.
//!
//! This module performs HTTPS requests to the rscripts public API on a worker
//! thread. The API key is read from `RSCRIPTS_API_KEY`, then the user config at
//! `~/.config/relapse-ui-synapse-style/config.json`, then an optional key
//! bundled inside the AppImage. The key is never compiled into the binary.

use std::cell::RefCell;
use std::env;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use serde_json::Value;

const API_BASE: &str = "https://api.rscripts.net";
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Clone, Debug)]
pub struct HubScript {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub game: String,
    pub creator: String,
    pub views: i64,
    pub likes: i64,
    pub dislikes: i64,
    pub key_system: bool,
    pub paid: bool,
    pub image_url: String,
    pub thumbnail: Option<Vec<u8>>,
    pub raw_script: String,
    pub script: String,
}

#[derive(Debug)]
pub enum Command {
    Trending,
    Search(String),
    Load(String),
}

#[derive(Debug)]
pub enum Event {
    Results(Vec<HubScript>),
    Loaded {
        title: String,
        source: String,
    },
    Error(String),
}

#[derive(Clone)]
pub struct Client {
    tx: Sender<Command>,
    events: Rc<RefCell<Receiver<Event>>>,
}

impl Client {
    pub fn start() -> Self {
        let (tx, commands) = mpsc::channel();
        let (events, event_rx) = mpsc::channel();
        thread::spawn(move || worker(commands, events));
        Self {
            tx,
            events: Rc::new(RefCell::new(event_rx)),
        }
    }

    pub fn try_recv(&self) -> Option<Event> {
        self.events.borrow_mut().try_recv().ok()
    }

    pub fn trending(&self) {
        let _ = self.tx.send(Command::Trending);
    }

    pub fn search(&self, query: &str) {
        let _ = self.tx.send(Command::Search(query.to_string()));
    }

    pub fn load(&self, slug: &str) {
        let _ = self.tx.send(Command::Load(slug.to_string()));
    }
}

fn worker(rx: Receiver<Command>, tx: Sender<Event>) {
    while let Ok(command) = rx.recv() {
        let result = match command {
            Command::Trending => get_json("/v1/trending?includeScript=false&htmlDescription=false")
                .map(|value| {
                    let mut scripts = parse_trending(&value);
                    hydrate_thumbnails(&mut scripts);
                    Event::Results(scripts)
                }),
            Command::Search(query) => {
                let path = format!(
                    "/v1/search?q={}&index=scripts&limit=20&page=1&includeScript=false&htmlDescription=false",
                    urlencode(&query)
                );
                get_json(&path).map(|value| {
                    let mut scripts = parse_scripts(&value);
                    hydrate_thumbnails(&mut scripts);
                    Event::Results(scripts)
                })
            }
            Command::Load(slug) => {
                let path = format!(
                    "/v1/scripts/{}?htmlDescription=false",
                    urlencode(&slug)
                );
                get_json(&path).map(|value| match parse_one(&value) {
                    Some(script) => Event::Loaded {
                        title: script.title,
                        source: if script.script.is_empty() {
                            script.raw_script
                        } else {
                            script.script
                        },
                    },
                    None => Event::Error("script response was missing fields".to_string()),
                })
            }
        };

        match result {
            Ok(event) => {
                let _ = tx.send(event);
            }
            Err(detail) => {
                let _ = tx.send(Event::Error(detail));
            }
        }
    }
}

/// Download script thumbnails in small batches so the hub stays responsive.
fn hydrate_thumbnails(scripts: &mut [HubScript]) {
    for batch in scripts.chunks_mut(4) {
        std::thread::scope(|scope| {
            for script in batch {
                let url = script.image_url.clone();
                scope.spawn(move || {
                    script.thumbnail = fetch_thumbnail(&url);
                });
            }
        });
    }
    let loaded = scripts.iter().filter(|script| script.thumbnail.is_some()).count();
    eprintln!("[relapse-ui] script hub thumbnails: {loaded}/{}", scripts.len());
}

/// The rscripts image host blocks some Rust HTTP clients at Cloudflare.
/// libcurl uses the system TLS stack and works reliably for these assets.
fn fetch_thumbnail(url: &str) -> Option<Vec<u8>> {
    if url.trim().is_empty() {
        return None;
    }

    let mut easy = curl::easy::Easy::new();
    easy.url(url).ok()?;
    easy.useragent(USER_AGENT).ok()?;
    easy.referer("https://rscripts.net/").ok()?;
    easy.follow_location(true).ok()?;
    easy.timeout(std::time::Duration::from_secs(15)).ok()?;

    let mut headers = curl::easy::List::new();
    headers
        .append("Accept: image/avif,image/webp,image/apng,image/*,*/*;q=0.8")
        .ok()?;
    headers.append("Origin: https://rscripts.net").ok()?;
    headers.append("Sec-Fetch-Dest: image").ok()?;
    headers.append("Sec-Fetch-Mode: no-cors").ok()?;
    headers.append("Sec-Fetch-Site: same-origin").ok()?;
    easy.http_headers(headers).ok()?;

    let mut bytes = Vec::new();
    {
        let mut transfer = easy.transfer();
        transfer
            .write_function(|chunk| {
                bytes.extend_from_slice(chunk);
                Ok(chunk.len())
            })
            .ok()?;
        transfer.perform().ok()?;
    }

    let status = easy.response_code().ok()?;
    if status != 200 || bytes.is_empty() || bytes.len() > 4 * 1024 * 1024 {
        eprintln!("[relapse-ui] thumbnail request failed for {url}: HTTP {status}");
        return None;
    }
    Some(bytes)
}

fn api_key() -> Result<String, String> {
    if let Ok(key) = env::var("RSCRIPTS_API_KEY") {
        if !key.trim().is_empty() {
            return Ok(key.trim().to_string());
        }
    }

    let config_home = env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(env::var("HOME").unwrap_or_else(|_| "/tmp".to_string()))
                .join(".config")
        });
    let user_config = config_home.join("relapse-ui-synapse-style/config.json");
    if let Some(key) = key_from_config(&user_config)? {
        return Ok(key);
    }

    if let Some(path) = bundled_config_path() {
        if let Some(key) = key_from_config(&path)? {
            return Ok(key);
        }
    }

    Err(format!(
        "missing rscripts API key (checked {}, and the bundled AppImage key)",
        user_config.display()
    ))
}

fn key_from_config(path: &Path) -> Result<Option<String>, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(None);
    };
    let value: Value = serde_json::from_str(&text)
        .map_err(|err| format!("invalid API key config {}: {err}", path.display()))?;
    Ok(value
        .get("rscripts_api_key")
        .or_else(|| value.get("api_key"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_string))
}

fn bundled_config_path() -> Option<PathBuf> {
    if let Ok(appdir) = env::var("APPDIR") {
        if !appdir.trim().is_empty() {
            return Some(
                PathBuf::from(appdir).join("usr/share/relapse-ui-synapse-style/config.json"),
            );
        }
    }

    let exe = env::current_exe().ok()?;
    let app_root = exe.parent()?.parent()?.parent()?;
    Some(app_root.join("usr/share/relapse-ui-synapse-style/config.json"))
}

fn get_json(path: &str) -> Result<Value, String> {
    let key = api_key()?;
    let url = format!("{API_BASE}{path}");
    let response = ureq::get(&url)
        .header("Authorization", format!("Bearer {key}"))
        .header("Accept", "application/json,text/plain,*/*")
        .header("User-Agent", USER_AGENT)
        .header("Origin", "https://rscripts.net")
        .header("Referer", "https://rscripts.net/")
        .call()
        .map_err(|err| format!("rscripts request failed: {err}"))?;
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|err| format!("could not read rscripts response: {err}"))?;
    let sanitized = sanitize_surrogates(&body);
    let value: Value =
        serde_json::from_str(&sanitized).map_err(|err| format!("invalid rscripts response: {err}"))?;
    if !value.get("success").and_then(Value::as_bool).unwrap_or(false) {
        let detail = value
            .get("error")
            .and_then(|error| error.get("message").and_then(Value::as_str))
            .or_else(|| value.get("error").and_then(Value::as_str))
            .or_else(|| value.get("message").and_then(Value::as_str))
            .unwrap_or("rscripts API error");
        return Err(detail.to_string());
    }
    Ok(value)
}

/// The rscripts API sometimes emits unpaired UTF-16 surrogate escapes such as
/// `\ud83d`, which Python accepts but `serde_json` rejects. Replace malformed
/// surrogate escapes with U+FFFD so the rest of the response is usable.
fn sanitize_surrogates(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 6 <= bytes.len() && bytes[i + 1] == b'u' {
            if let Some(code) = hex4(&bytes[i + 2..i + 6]) {
                if (0xD800..=0xDBFF).contains(&code) {
                    let has_low_surrogate = i + 12 <= bytes.len()
                        && bytes[i + 6] == b'\\'
                        && bytes[i + 7] == b'u'
                        && hex4(&bytes[i + 8..i + 12])
                            .map(|next| (0xDC00..=0xDFFF).contains(&next))
                            .unwrap_or(false);
                    if has_low_surrogate {
                        out.push_str(&input[i..i + 12]);
                        i += 12;
                        continue;
                    }
                    out.push_str("\\uFFFD");
                    i += 6;
                    continue;
                }
                if (0xDC00..=0xDFFF).contains(&code) {
                    out.push_str("\\uFFFD");
                    i += 6;
                    continue;
                }
            }
        }

        let ch = input[i..].chars().next().expect("non-empty UTF-8 slice");
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn hex4(bytes: &[u8]) -> Option<u16> {
    if bytes.len() < 4 {
        return None;
    }
    let mut value = 0u16;
    for &byte in &bytes[..4] {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => return None,
        };
        value = value * 16 + digit as u16;
    }
    Some(value)
}

fn parse_trending(value: &Value) -> Vec<HubScript> {
    let data = &value["data"];
    let mut scripts = Vec::new();
    for key in ["rising", "trending"] {
        if let Some(items) = data.get(key).and_then(Value::as_array) {
            scripts.extend(items.iter().filter_map(parse_script));
        }
    }
    dedupe(scripts)
}

fn parse_scripts(value: &Value) -> Vec<HubScript> {
    let data = &value["data"];
    let items = data
        .as_array()
        .or_else(|| data.get("scripts").and_then(Value::as_array));
    let scripts = items
        .into_iter()
        .flatten()
        .filter_map(parse_script)
        .collect();
    dedupe(scripts)
}

fn parse_one(value: &Value) -> Option<HubScript> {
    parse_script(&value["data"])
}

fn parse_script(value: &Value) -> Option<HubScript> {
    let slug = str_field(value, "slug");
    if slug.is_empty() {
        return None;
    }
    Some(HubScript {
        id: str_field(value, "id"),
        slug,
        title: str_field(value, "title"),
        description: str_field(value, "description"),
        game: value
            .get("game")
            .and_then(|game| game.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        creator: value
            .get("creator")
            .and_then(|creator| creator.get("username"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        views: int_field(value, "views"),
        likes: int_field(value, "likes"),
        dislikes: int_field(value, "dislikes"),
        key_system: value
            .get("isKeySystem")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        paid: value
            .get("isPaid")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        image_url: str_field(value, "imageUrl"),
        thumbnail: None,
        raw_script: str_field(value, "rawScript"),
        script: str_field(value, "script"),
    })
}

fn dedupe(scripts: Vec<HubScript>) -> Vec<HubScript> {
    let mut seen: Vec<String> = Vec::new();
    let mut unique = Vec::new();
    for script in scripts {
        if seen.contains(&script.slug) {
            continue;
        }
        seen.push(script.slug.clone());
        unique.push(script);
    }
    unique
}

fn str_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn int_field(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(0)
}

fn urlencode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_and_trending_results() {
        let search: Value = serde_json::from_str(
            r#"{"success":true,"data":{"scripts":[{"id":"1","slug":"free-admin","title":"Admin","views":5,"likes":2,"imageUrl":"https://example.test/thumb.webp","script":"print(1)"}]}}"#,
        )
        .unwrap();
        let scripts = parse_scripts(&search);
        assert_eq!(scripts.len(), 1);
        assert_eq!(scripts[0].slug, "free-admin");
        assert_eq!(scripts[0].script, "print(1)");
        assert_eq!(scripts[0].image_url, "https://example.test/thumb.webp");

        let trending: Value = serde_json::from_str(
            r#"{"success":true,"data":{"rising":[{"id":"1","slug":"a","title":"A"}],"trending":[{"id":"1","slug":"a","title":"A"},{"id":"2","slug":"b","title":"B"}]}}"#,
        )
        .unwrap();
        assert_eq!(parse_trending(&trending).len(), 2);
    }

    #[test]
    fn urlencodes_search_queries() {
        assert_eq!(urlencode("a b&c"), "a%20b%26c");
    }

    #[test]
    fn sanitizes_lone_surrogate_escapes() {
        let raw = r#"{"description":"ok \ud83d and pair \ud83d\ude00"}"#;
        let clean = sanitize_surrogates(raw);
        let value: Value = serde_json::from_str(&clean).unwrap();
        assert_eq!(value["description"], "ok \u{fffd} and pair \u{1f600}");
    }

    #[test]
    fn reads_key_from_config_file() {
        let path = env::temp_dir().join(format!(
            "relapse-ui-key-test-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, r#"{"rscripts_api_key":"  test-key  "}"#).unwrap();
        assert_eq!(key_from_config(&path).unwrap().as_deref(), Some("test-key"));
        std::fs::remove_file(&path).unwrap();
    }

}
