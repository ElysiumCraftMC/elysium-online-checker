use chrono::NaiveDateTime;
use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    Login,
    Logout,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct LogEvent {
    pub player: String,
    pub timestamp: NaiveDateTime,
    pub event_type: EventType,
}

impl LogEvent {
    pub fn new(player: String, timestamp: NaiveDateTime, event_type: EventType) -> Self {
        Self { player, timestamp, event_type }
    }
}

fn parse_log_datetime(date_str: &str, time_str: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(&format!("{} {}", date_str, time_str), "%d/%m/%Y %H:%M:%S").ok()
}

pub fn parse_events(content: &str, player_filters: &[&str]) -> Vec<LogEvent> {
    let login_re = Regex::new(
        r"\[(\d{2}/\d{2}/\d{4}) - (\d{2}:\d{2}:\d{2})\].*\[voicechat\] Player (\w+) \([^)]+\) successfully connected"
    ).unwrap();
    let logout_re = Regex::new(
        r"\[(\d{2}/\d{2}/\d{4}) - (\d{2}:\d{2}:\d{2})\].*\[voicechat\] Disconnecting client (\w+)",
    ).unwrap();

    let filters_lower: Vec<String> = player_filters.iter().map(|f| f.to_lowercase()).collect();
    let matches = |name: &str| filters_lower.contains(&name.to_lowercase());

    let mut events = Vec::new();

    for line in content.lines() {
        for (re, event_type) in [(&login_re, EventType::Login), (&logout_re, EventType::Logout)] {
            if let Some(caps) = re.captures(line) {
                let player = &caps[3];
                if matches(player) && let Some(timestamp) = parse_log_datetime(&caps[1], &caps[2]) {
                    events.push(LogEvent::new(player.to_string(), timestamp, event_type));
                }
            }
        }
    }

    events.sort_by_key(|a| a.timestamp);
    events
}