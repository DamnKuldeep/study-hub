//! Which web search services can be used right now, and when a used-up one comes back.
//!
//! Free web search keys come with allowances: TinyFish gives a number of searches per day (reset 00:00 UTC) and Exa a
//! dollar credit per month. This remembers what the app has used, learns from the service when an allowance is gone
//! (a 429 or 402 answer), skips that service until it resets, and tries it again on its own after that.
//! Everything here is plain logic with no network, so it can be tested.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    TinyFish,
    Exa,
    DuckDuckGo,
    Wikipedia,
}

impl Source {
    pub const ALL: [Source; 4] = [Source::TinyFish, Source::Exa, Source::DuckDuckGo, Source::Wikipedia];

    pub fn id(self) -> &'static str {
        match self {
            Source::TinyFish => "tinyfish",
            Source::Exa => "exa",
            Source::DuckDuckGo => "duckduckgo",
            Source::Wikipedia => "wikipedia",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Source::TinyFish => "TinyFish",
            Source::Exa => "Exa",
            Source::DuckDuckGo => "DuckDuckGo",
            Source::Wikipedia => "Wikipedia",
        }
    }
    /// The name of the saved key, for services that need one.
    pub fn key_name(self) -> Option<&'static str> {
        match self {
            Source::TinyFish => Some("tinyfish_api_key"),
            Source::Exa => Some("exa_api_key"),
            _ => None,
        }
    }
    /// What the free plan allows, as the app knows it (shown in Settings; the service's own answers decide in the end).
    pub fn allowance(self) -> &'static str {
        match self {
            Source::TinyFish => "12,000 searches a day, 30 a minute. Resets at 00:00 UTC.",
            Source::Exa => "$10 of credit a month (about 1,400 searches), plus a one-time $10 bonus. Resets on the 1st (UTC).",
            Source::DuckDuckGo => "No key, no fixed limit, but it sometimes refuses automated searches.",
            Source::Wikipedia => "No key. Encyclopedia questions only.",
        }
    }
}

/// Per-minute ceiling kept below TinyFish's 30 so a burst of searches never trips it.
const TINYFISH_PER_MINUTE: usize = 28;
/// A used-up service is asked again at least this often, in case the allowance was topped up.
const RECHECK: i64 = 6 * 3600;

// ---- calendar arithmetic (UTC) ----

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn day_key(now: i64) -> String {
    let (y, m, d) = civil_from_days(now.div_euclid(86_400));
    format!("{y}-{m:02}-{d:02}")
}

pub fn month_key(now: i64) -> String {
    let (y, m, _) = civil_from_days(now.div_euclid(86_400));
    format!("{y}-{m:02}")
}

/// The next 00:00 UTC.
pub fn next_midnight(now: i64) -> i64 {
    (now.div_euclid(86_400) + 1) * 86_400
}

/// 00:00 UTC on the 1st of next month.
pub fn next_month(now: i64) -> i64 {
    let (y, m, _) = civil_from_days(now.div_euclid(86_400));
    let (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_from_civil(y, m, 1) * 86_400
}

/// "00:00 UTC on 7 Dec" in words, plus how long that is from now, for messages.
pub fn when(at: i64, now: i64) -> String {
    let (_, m, d) = civil_from_days(at.div_euclid(86_400));
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let secs = (at - now).max(0);
    let span = if secs >= 86_400 { format!("{} days", (secs + 43_200) / 86_400) } else if secs >= 3600 { format!("{} h", (secs + 1800) / 3600) } else { format!("{} min", (secs + 59) / 60) };
    format!("{} {} at {:02}:{:02} UTC (in about {span})", d, MONTHS[(m - 1) as usize], (at.rem_euclid(86_400)) / 3600, (at.rem_euclid(3600)) / 60)
}

// ---- how a service says no ----

#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// The allowance is used up; usable again at `reset` (when it renews).
    Exhausted { reset: i64 },
    /// Too many requests this moment; try again in a few seconds.
    Busy { secs: i64 },
    /// The key was refused.
    BadKey,
    /// The service is down or answered nonsense.
    Down,
}

/// What an error answer from a service means. `retry_after` is the Retry-After header, in seconds, if there was one.
pub fn classify(src: Source, status: u16, body: &str, retry_after: Option<i64>, now: i64) -> Failure {
    let b = body.to_lowercase();
    let daily = next_midnight(now);
    let monthly = next_month(now);
    match (src, status) {
        (_, 401) => Failure::BadKey,
        (Source::TinyFish, 402) => Failure::Exhausted { reset: daily },
        (Source::TinyFish, 429) if b.contains("free_allowance_exhausted") || b.contains("insufficient_credits") => Failure::Exhausted { reset: daily },
        (Source::Exa, 402) => Failure::Exhausted { reset: monthly },
        (Source::Exa, 403) if b.contains("credit") || b.contains("quota") || b.contains("limit") => Failure::Exhausted { reset: monthly },
        (Source::Exa, 429) if b.contains("credit") || b.contains("quota") || b.contains("exceeded your") => Failure::Exhausted { reset: monthly },
        (_, 403) => Failure::BadKey,
        (_, 429) => Failure::Busy { secs: retry_after.unwrap_or(30).clamp(2, 300) },
        _ => Failure::Down,
    }
}

// ---- remembered use ----

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Counter {
    pub day: String,
    pub today: u32,
    pub month: String,
    pub this_month: u32,
    /// Do not try before this time.
    pub blocked_until: i64,
    /// When the allowance really renews (can be later than `blocked_until`, which is rechecked sooner).
    pub resets_at: i64,
    pub reason: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Quota {
    pub services: HashMap<String, Counter>,
    #[serde(skip)]
    recent: HashMap<String, VecDeque<i64>>,
}

/// A service as the Settings page shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Status {
    pub id: &'static str,
    pub name: &'static str,
    pub key_saved: bool,
    pub allowance: &'static str,
    pub used_today: u32,
    pub used_month: u32,
    /// "ready", "waiting" (used up or refused, will be retried), "no key"
    pub state: &'static str,
    pub note: String,
}

impl Quota {
    pub fn from_json(json: &str) -> Quota {
        serde_json::from_str(json).unwrap_or_default()
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    fn counter(&mut self, src: Source, now: i64) -> &mut Counter {
        let c = self.services.entry(src.id().to_string()).or_default();
        let (day, month) = (day_key(now), month_key(now));
        if c.day != day {
            c.day = day;
            c.today = 0;
        }
        if c.month != month {
            c.month = month;
            c.this_month = 0;
        }
        if c.blocked_until != 0 && now >= c.blocked_until {
            c.blocked_until = 0;
            c.reason.clear();
        }
        c
    }

    /// Whether to try this service now.
    pub fn usable(&mut self, src: Source, now: i64) -> bool {
        if self.counter(src, now).blocked_until > now {
            return false;
        }
        if src == Source::TinyFish {
            let q = self.recent.entry(src.id().to_string()).or_default();
            while q.front().is_some_and(|t| now - t >= 60) {
                q.pop_front();
            }
            return q.len() < TINYFISH_PER_MINUTE;
        }
        true
    }

    /// A request was sent.
    pub fn record(&mut self, src: Source, now: i64) {
        let c = self.counter(src, now);
        c.today += 1;
        c.this_month += 1;
        self.recent.entry(src.id().to_string()).or_default().push_back(now);
    }

    /// A request worked: forget an old refusal.
    pub fn ok(&mut self, src: Source, now: i64) {
        let c = self.counter(src, now);
        c.blocked_until = 0;
        c.reason.clear();
    }

    /// A request was refused: skip this service for a while.
    pub fn fail(&mut self, src: Source, failure: &Failure, now: i64) {
        let c = self.counter(src, now);
        match failure {
            Failure::Exhausted { reset } => {
                c.resets_at = *reset;
                c.blocked_until = (*reset).min(now + RECHECK);
                c.reason = format!("allowance used up, renews {}", when(*reset, now));
            }
            Failure::Busy { secs } => {
                c.blocked_until = now + secs;
                c.reason = "busy for a moment".into();
            }
            Failure::BadKey => {
                c.blocked_until = now + 600;
                c.reason = "key was refused, check it in Settings".into();
            }
            Failure::Down => {
                c.blocked_until = now + 120;
                c.reason = "not answering".into();
            }
        }
    }

    pub fn status(&mut self, src: Source, key_saved: bool, now: i64) -> Status {
        let needs_key = src.key_name().is_some();
        let c = self.counter(src, now).clone();
        let (state, note) = if needs_key && !key_saved {
            ("no key", String::new())
        } else if c.blocked_until > now {
            ("waiting", c.reason.clone())
        } else {
            ("ready", String::new())
        };
        Status { id: src.id(), name: src.name(), key_saved: key_saved || !needs_key, allowance: src.allowance(), used_today: c.today, used_month: c.this_month, state, note }
    }
}

/// When the first used-up service among `waiting` comes back, for the message shown when nothing is left.
pub fn earliest(quota: &Quota, now: i64) -> Option<(Source, i64)> {
    Source::ALL.iter().filter_map(|s| quota.services.get(s.id()).filter(|c| c.blocked_until > now).map(|c| (*s, if c.resets_at > now { c.resets_at } else { c.blocked_until }))).min_by_key(|(_, t)| *t)
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-06 01:57 UTC
    const NOW: i64 = 1_796_522_220;

    #[test]
    fn calendar_helpers() {
        assert_eq!(day_key(NOW), "2026-12-06");
        assert_eq!(month_key(NOW), "2026-12");
        assert_eq!(day_key(next_midnight(NOW)), "2026-12-07");
        assert_eq!(next_midnight(NOW) % 86_400, 0);
        assert_eq!(day_key(next_month(NOW)), "2027-01-01");
        assert_eq!(day_key(next_month(1_704_067_200 + 40 * 86_400)), "2024-03-01");
        assert_eq!(day_key(next_month(951_782_400)), "2000-03-01");
        assert_eq!(when(next_midnight(NOW), NOW), "7 Dec at 00:00 UTC (in about 22 h)");
        assert!(when(next_month(NOW), NOW).starts_with("1 Jan at 00:00 UTC (in about 26 days)"));
    }

    #[test]
    fn errors_are_read_the_way_each_service_documents_them() {
        let day = next_midnight(NOW);
        let tf = |s, b: &str| classify(Source::TinyFish, s, b, None, NOW);
        assert_eq!(tf(401, ""), Failure::BadKey);
        assert_eq!(tf(402, r#"{"error":{"code":"INSUFFICIENT_CREDITS"}}"#), Failure::Exhausted { reset: day });
        assert_eq!(tf(429, r#"{"error":{"code":"RATE_LIMIT_EXCEEDED","details":{"reason":"free_allowance_exhausted"}}}"#), Failure::Exhausted { reset: day });
        assert_eq!(tf(429, r#"{"error":{"code":"RATE_LIMIT_EXCEEDED"}}"#), Failure::Busy { secs: 30 });
        assert_eq!(classify(Source::TinyFish, 429, "", Some(7), NOW), Failure::Busy { secs: 7 });
        assert_eq!(tf(503, ""), Failure::Down);
        assert_eq!(classify(Source::Exa, 402, "no credits", None, NOW), Failure::Exhausted { reset: next_month(NOW) });
        assert_eq!(classify(Source::Exa, 429, "rate", Some(1000), NOW), Failure::Busy { secs: 300 });
    }

    #[test]
    fn a_used_up_service_is_skipped_then_comes_back_by_itself() {
        let mut q = Quota::default();
        assert!(q.usable(Source::TinyFish, NOW));
        q.fail(Source::TinyFish, &Failure::Exhausted { reset: next_midnight(NOW) }, NOW);
        assert!(!q.usable(Source::TinyFish, NOW + 60));
        assert!(q.usable(Source::Exa, NOW + 60), "other services are unaffected");
        // asked again within hours, in case the allowance was topped up
        assert!(q.usable(Source::TinyFish, NOW + 6 * 3600));
        q.fail(Source::TinyFish, &Failure::Exhausted { reset: next_midnight(NOW) }, NOW + 6 * 3600);
        assert!(q.usable(Source::TinyFish, next_midnight(NOW) + 1), "back after the reset");
        assert_eq!(q.status(Source::TinyFish, true, next_midnight(NOW) + 1).state, "ready");
        let mut q = Quota::default();
        q.fail(Source::Exa, &Failure::Exhausted { reset: next_month(NOW) }, NOW);
        assert_eq!(earliest(&q, NOW), Some((Source::Exa, next_month(NOW))));
        let s = q.status(Source::Exa, true, NOW);
        assert_eq!(s.state, "waiting");
        assert!(s.note.contains("1 Jan"), "{}", s.note);
    }

    #[test]
    fn counts_roll_over_each_day_and_month_and_survive_a_restart() {
        let mut q = Quota::default();
        for _ in 0..5 {
            q.record(Source::Exa, NOW);
        }
        assert_eq!((q.status(Source::Exa, true, NOW).used_today, q.status(Source::Exa, true, NOW).used_month), (5, 5));
        let tomorrow = next_midnight(NOW) + 5;
        assert_eq!((q.status(Source::Exa, true, tomorrow).used_today, q.status(Source::Exa, true, tomorrow).used_month), (0, 5));
        let next = next_month(NOW) + 5;
        assert_eq!(q.status(Source::Exa, true, next).used_month, 0);
        let mut q = Quota::default();
        for _ in 0..6 {
            q.record(Source::Exa, NOW);
        }
        let again = Quota::from_json(&q.to_json());
        assert_eq!(again.services["exa"].today, 6);
        assert!(Quota::from_json("garbage").services.is_empty());
    }

    #[test]
    fn tinyfish_is_paced_under_its_per_minute_limit() {
        let mut q = Quota::default();
        for _ in 0..TINYFISH_PER_MINUTE {
            assert!(q.usable(Source::TinyFish, NOW));
            q.record(Source::TinyFish, NOW);
        }
        assert!(!q.usable(Source::TinyFish, NOW + 10), "wait for the next minute");
        assert!(q.usable(Source::TinyFish, NOW + 61));
    }

    #[test]
    fn a_service_without_a_key_says_so() {
        let mut q = Quota::default();
        assert_eq!(q.status(Source::Exa, false, NOW).state, "no key");
        assert_eq!(q.status(Source::DuckDuckGo, false, NOW).state, "ready");
        q.fail(Source::TinyFish, &Failure::BadKey, NOW);
        assert!(q.status(Source::TinyFish, true, NOW).note.contains("refused"));
    }
}
