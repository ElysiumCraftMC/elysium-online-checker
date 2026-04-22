use chrono::{NaiveDateTime, NaiveTime, TimeDelta};

use crate::log_parser::{EventType, LogEvent};

const RESTART_MORNING: NaiveTime = match NaiveTime::from_hms_opt(7, 0, 0) {
    Some(t) => t,
    None => panic!("Invalid time"),
};
const RESTART_EVENING: NaiveTime = match NaiveTime::from_hms_opt(19, 0, 0) {
    Some(t) => t,
    None => panic!("Invalid time"),
};

#[derive(Debug, Clone)]
pub struct Session {
    pub login: NaiveDateTime,
    pub logout: Option<NaiveDateTime>,
    pub is_ongoing: bool,
}

impl Session {
    pub fn new(login: NaiveDateTime) -> Self {
        Self { login, logout: None, is_ongoing: false }
    }

    pub fn with_logout(login: NaiveDateTime, logout: NaiveDateTime) -> Self {
        Self { login, logout: Some(logout), is_ongoing: false }
    }

    pub fn duration(&self) -> Option<TimeDelta> {
        self.logout.map(|logout| logout - self.login)
    }

    pub fn contains(&self, time: NaiveDateTime) -> bool {
        if time < self.login {
            return false;
        }
        match self.logout {
            Some(logout) => time <= logout,
            None => self.is_ongoing,
        }
    }
}

fn next_restart_after(dt: NaiveDateTime) -> NaiveDateTime {
    let time = dt.time();
    let date = dt.date();

    if time < RESTART_MORNING {
        date.and_time(RESTART_MORNING)
    } else if time < RESTART_EVENING {
        date.and_time(RESTART_EVENING)
    } else {
        date.succ_opt()
            .unwrap_or(date)
            .and_time(RESTART_MORNING)
    }
}

pub fn build_sessions(events: Vec<LogEvent>, mark_last_as_ongoing: bool) -> Vec<Session> {
    let mut sessions: Vec<Session> = Vec::new();
    let mut current_login: Option<NaiveDateTime> = None;

    for event in events {
        match event.event_type {
            EventType::Login => {
                if let Some(login_time) = current_login {
                    let restart = next_restart_after(login_time);
                    let close_time = if restart < event.timestamp { restart } else { event.timestamp };
                    sessions.push(Session::with_logout(login_time, close_time));
                }
                current_login = Some(event.timestamp);
            }
            EventType::Logout => {
                if let Some(login_time) = current_login {
                    sessions.push(Session::with_logout(login_time, event.timestamp));
                    current_login = None;
                }
            }
        }
    }

    if let Some(login_time) = current_login {
        if mark_last_as_ongoing {
            let mut session = Session::new(login_time);
            session.is_ongoing = true;
            sessions.push(session);
        } else {
            sessions.push(Session::with_logout(login_time, next_restart_after(login_time)));
        }
    }

    sessions
}

pub fn find_session_at(sessions: &[Session], query_time: NaiveDateTime) -> Option<&Session> {
    sessions.iter().find(|s| s.contains(query_time))
}

pub fn is_online_at(sessions: &[Session], query_time: NaiveDateTime) -> bool {
    find_session_at(sessions, query_time).is_some()
}

pub fn format_duration(duration: TimeDelta) -> String {
    let total_seconds = duration.num_seconds();
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    if hours > 0 {
        format!("{}h {}m {}s", hours, minutes, seconds)
    } else if minutes > 0 {
        format!("{}m {}s", minutes, seconds)
    } else {
        format!("{}s", seconds)
    }
}