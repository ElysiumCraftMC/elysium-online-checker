mod file_handler;
mod log_parser;
mod session;

use chrono::{Local, NaiveDateTime};
use std::env;
use std::path::Path;
use std::process;

use file_handler::{list_relevant_files, read_log_file};
use log_parser::parse_events;
use session::{build_sessions, find_session_at, format_duration, is_online_at};

const USAGE: &str = "Usage: elysium-online-checker <logs_dir> <player_name> \"DD/MM/YYYY HH:MM:SS\"

Arguments:
  logs_dir     Path to the Minecraft server logs directory
  player_name  Name(s) of the player to check (case-insensitive).
               Separate multiple nicknames with | to match any of them.
  datetime     Date and time to check if player was online

Examples:
  elysium-online-checker /srv/minecraft/logs Joan \"27/02/2026 19:45:00\"
  elysium-online-checker /srv/minecraft/logs \"Joan|JoanAlt\" \"27/02/2026 19:45:00\"";

fn parse_query_datetime(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%d/%m/%Y %H:%M:%S").ok()
}

fn format_session_timeslot(session: &session::Session) -> String {
    let login_str = session.login.format("%d/%m/%Y %H:%M:%S");
    let logout_str = if session.is_ongoing {
        "ongoing".to_string()
    } else if let Some(logout) = session.logout {
        logout.format("%d/%m/%Y %H:%M:%S").to_string()
    } else {
        "unknown".to_string()
    };
    format!("{} -> {}", login_str, logout_str)
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() != 4 {
        eprintln!("{}", USAGE);
        process::exit(1);
    }

    let logs_dir = Path::new(&args[1]);
    let player_arg = &args[2];
    let datetime_str = &args[3];

    let player_names: Vec<&str> = player_arg
        .split('|')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    if player_names.is_empty() {
        eprintln!("Error: player_name argument is empty");
        process::exit(1);
    }

    let player_display = player_names.join(" | ");

    if !logs_dir.is_dir() {
        eprintln!("Error: '{}' is not a valid directory", logs_dir.display());
        process::exit(1);
    }

    let query_time = match parse_query_datetime(datetime_str) {
        Some(dt) => dt,
        None => {
            eprintln!("Error: Invalid datetime format '{}'", datetime_str);
            eprintln!("Expected format: DD/MM/YYYY HH:MM:SS");
            eprintln!("Example: 27/02/2026 19:45:00");
            process::exit(1);
        }
    };

    let query_date = query_time.date();

    let log_files = match list_relevant_files(logs_dir, query_date) {
        Ok(files) => files,
        Err(e) => {
            eprintln!("Error reading logs directory: {}", e);
            process::exit(1);
        }
    };

    if log_files.is_empty() {
        eprintln!("No log files found for date range around {}", query_date);
        process::exit(1);
    }

    let mut log_contents: Vec<String> = Vec::new();
    let mut has_latest_log = false;

    for log_file in &log_files {
        let filename = log_file
            .path
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("");

        if filename == "latest.log" {
            has_latest_log = true;
        }

        match read_log_file(&log_file.path) {
            Ok(content) => log_contents.push(content),
            Err(e) => eprintln!(
                "Warning: Could not read '{}': {}",
                log_file.path.display(),
                e
            ),
        }
    }

    let today = Local::now().date_naive();
    let mark_ongoing = has_latest_log && query_date == today;

    println!("Query time: {}", query_time.format("%d/%m/%Y %H:%M:%S"));
    println!();

    struct ReportEntry<'a> {
        name: &'a str,
        online: bool,
        timeslot: Option<String>,
    }

    let mut any_online = false;
    let mut report: Vec<ReportEntry> = Vec::new();

    for name in &player_names {
        let mut events = Vec::new();
        for content in &log_contents {
            events.extend(parse_events(content, &[name]));
        }
        events.sort_by_key(|a| a.timestamp);

        let sessions = build_sessions(events, mark_ongoing);
        let online = is_online_at(&sessions, query_time);
        if online {
            any_online = true;
        }

        println!("-- {}: {} --", name, if online { "ONLINE" } else { "offline" });

        if sessions.is_empty() {
            println!("  No sessions found");
        } else {
            println!("  Sessions found ({}):", sessions.len());
            let active_session = find_session_at(&sessions, query_time);

            for (i, session) in sessions.iter().enumerate() {
                let timeslot = format_session_timeslot(session);

                let duration_str = if let Some(duration) = session.duration() {
                    format!(" ({})", format_duration(duration))
                } else if session.is_ongoing {
                    " (ongoing)".to_string()
                } else {
                    String::new()
                };

                let marker =
                    if active_session.is_some() && std::ptr::eq(active_session.unwrap(), session) {
                        " <- ONLINE"
                    } else {
                        ""
                    };

                println!("  [{}] {}{}{}", i + 1, timeslot, duration_str, marker);
            }
        }
        println!();

        if player_names.len() > 1 {
            let timeslot = find_session_at(&sessions, query_time)
                .map(format_session_timeslot);
            report.push(ReportEntry { name, online, timeslot });
        }
    }

    if player_names.len() > 1 {
        println!("=== Report for {} ===", query_time.format("%d/%m/%Y %H:%M:%S"));
        for entry in &report {
            println!("{}: {}", entry.name, if entry.online { "ONLINE" } else { "offline" });
            if let Some(ref slot) = entry.timeslot {
                println!("  {}", slot);
            }
            println!();
        }
        println!();
        if any_online {
            println!(
                "Result: {} WAS ONLINE at {}",
                player_display,
                query_time.format("%d/%m/%Y %H:%M:%S")
            );
        } else {
            println!(
                "Result: {} was NOT ONLINE at {}",
                player_display,
                query_time.format("%d/%m/%Y %H:%M:%S")
            );
        }
    }
}
