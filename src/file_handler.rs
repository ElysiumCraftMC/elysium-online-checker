use chrono::NaiveDate;
use flate2::read::GzDecoder;
use regex::Regex;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct LogFile {
    pub path: PathBuf,
    pub date: Option<NaiveDate>,
    pub version: Option<u32>,
}

impl LogFile {
    pub fn new(path: PathBuf, date: Option<NaiveDate>, version: Option<u32>) -> Self {
        Self { path, date, version }
    }
}

fn parse_log_filename(filename: &str) -> Option<(NaiveDate, u32)> {
    let re = Regex::new(r"^(\d{4})-(\d{2})-(\d{2})-(\d+)\.log\.gz$").unwrap();
    let caps = re.captures(filename)?;
    let date = NaiveDate::from_ymd_opt(
        caps[1].parse().ok()?,
        caps[2].parse().ok()?,
        caps[3].parse().ok()?,
    )?;
    Some((date, caps[4].parse().ok()?))
}

fn is_valid_log_file(filename: &str) -> bool {
    filename == "latest.log"
        || (filename.ends_with(".log.gz")
            && !filename.starts_with("debug")
            && parse_log_filename(filename).is_some())
}

pub fn list_relevant_files(dir: &Path, query_date: NaiveDate) -> io::Result<Vec<LogFile>> {
    let day_before = query_date.pred_opt().unwrap_or(query_date);
    let day_after = query_date.succ_opt().unwrap_or(query_date);

    let mut log_files: Vec<LogFile> = Vec::new();

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            continue;
        }

        let filename = match path.file_name().and_then(|f| f.to_str()) {
            Some(name) => name,
            None => continue,
        };

        if !is_valid_log_file(filename) {
            continue;
        }

        if filename == "latest.log" {
            log_files.push(LogFile::new(path, None, None));
            continue;
        }

        if let Some((date, version)) = parse_log_filename(filename)
            && (date == day_before || date == query_date || date == day_after)
        {
            log_files.push(LogFile::new(path, Some(date), Some(version)));
        }
    }

    log_files.sort_by(|a, b| match (&a.date, &b.date) {
        (Some(da), Some(db)) => da.cmp(db).then_with(|| a.version.cmp(&b.version)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });

    Ok(log_files)
}

pub fn read_log_file(path: &Path) -> io::Result<String> {
    let filename = path.file_name().and_then(|f| f.to_str()).unwrap_or("");

    if filename.ends_with(".gz") {
        let mut content = String::new();
        GzDecoder::new(BufReader::new(File::open(path)?)).read_to_string(&mut content)?;
        Ok(content)
    } else {
        fs::read_to_string(path)
    }
}