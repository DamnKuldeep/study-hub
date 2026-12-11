//! Pure helpers for YouTube links and API values (no network here).

/// What a pasted link points at.
#[derive(Debug, PartialEq, Eq)]
pub enum Link {
    Playlist(String),
    Video(String),
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Playlist wins over video: a watch link with `list=` is treated as the playlist.
pub fn parse_link(input: &str) -> Option<Link> {
    let input = input.trim();
    let rest = input.split("://").nth(1).unwrap_or(input);
    let (host_path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let query = query.split('#').next().unwrap_or("");
    let (host, path) = host_path.split_once('/').unwrap_or((host_path, ""));
    let host = host.trim_start_matches("www.").trim_start_matches("m.");
    if let Some(list) = query_param(query, "list").filter(|l| valid_id(l)) {
        if host.ends_with("youtube.com") || host == "youtu.be" {
            return Some(Link::Playlist(list.to_string()));
        }
    }
    let video = match host {
        "youtu.be" => path.split('/').next().map(str::to_string),
        h if h.ends_with("youtube.com") => match path.split('/').next() {
            Some("watch") => query_param(query, "v").map(str::to_string),
            Some("shorts") | Some("embed") | Some("live") => path.split('/').nth(1).map(str::to_string),
            _ => None,
        },
        _ => None,
    };
    video.filter(|v| valid_id(v)).map(Link::Video)
}

/// "PT1H2M3S" -> seconds. Unknown shapes give 0.
pub fn parse_iso_duration(s: &str) -> i64 {
    let Some(mut rest) = s.strip_prefix('P') else { return 0 };
    let mut total = 0;
    let mut num = String::new();
    let mut in_time = false;
    for c in std::mem::take(&mut rest).chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            _ => {
                let n: i64 = num.parse().unwrap_or(0);
                num.clear();
                total += n * match (c, in_time) {
                    ('D', _) => 86_400,
                    ('H', true) => 3_600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => 0,
                };
            }
        }
    }
    total
}
