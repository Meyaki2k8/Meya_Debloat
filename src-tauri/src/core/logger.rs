use chrono::Local;
use std::fs::{create_dir_all, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOG_MUTEX: Mutex<()> = Mutex::new(());

pub fn get_app_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("MeyaDebloat")
}

pub fn get_logs_dir() -> PathBuf {
    get_app_data_dir().join("logs")
}

pub fn get_log_file_path() -> PathBuf {
    get_logs_dir().join("app.log")
}

pub fn log_entry(level: &str, message: &str) {
    let _guard = LOG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let logs_dir = get_logs_dir();
    let _ = create_dir_all(&logs_dir);
    let log_file = get_log_file_path();

    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
    let log_line = format!("[{}] [{}] {}\n", timestamp, level, message);

    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_file)
    {
        let _ = file.write_all(log_line.as_bytes());
    }
}

pub fn read_all_logs() -> String {
    let log_file = get_log_file_path();
    std::fs::read_to_string(log_file).unwrap_or_else(|_| "Không tìm thấy file log.".to_string())
}
