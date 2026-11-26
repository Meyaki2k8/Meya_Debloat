use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::core::logger::log_entry;

/// Cờ Win32 CREATE_NO_WINDOW (0x08000000)
/// Ngăn chặn tuyệt đối cửa sổ console / cmd / powershell bật lên màn hình
pub const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Mức Timeout đề xuất cho từng loại tác vụ hệ thống
pub const RESTORE_POINT_TIMEOUT: Duration = Duration::from_secs(15);
pub const ONEDRIVE_TIMEOUT: Duration = Duration::from_secs(20);
pub const APPX_TIMEOUT: Duration = Duration::from_secs(60);
pub const SCHTASKS_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct ProcessOutput {
    pub success: bool,
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Khởi chạy tiến trình con an toàn với cờ CREATE_NO_WINDOW và Timeout cứng.
/// Đọc song song stdout và stderr qua luồng phụ để chống deadlock bộ đệm pipe 64KB của OS.
pub fn run_command_with_timeout(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<ProcessOutput, String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể khởi chạy tiến trình '{}': {}", program, e))?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let stdout_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut stream) = stdout_pipe.take() {
            let _ = stream.read_to_end(&mut buf);
        }
        buf
    });

    let stderr_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut stream) = stderr_pipe.take() {
            let _ = stream.read_to_end(&mut buf);
        }
        buf
    });

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout_bytes = stdout_handle.join().unwrap_or_default();
                let stderr_bytes = stderr_handle.join().unwrap_or_default();
                let stdout_str = String::from_utf8_lossy(&stdout_bytes).to_string();
                let stderr_str = String::from_utf8_lossy(&stderr_bytes).to_string();
                return Ok(ProcessOutput {
                    success: status.success(),
                    status_code: status.code(),
                    stdout: stdout_str,
                    stderr: stderr_str,
                });
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_handle.join();
                    let _ = stderr_handle.join();
                    let warn_msg = format!(
                        "Tiến trình '{}' vượt quá thời gian chờ (timeout {}s), đã bị hủy cưỡng bức.",
                        program,
                        timeout.as_secs()
                    );
                    log_entry("WARN", &warn_msg);
                    return Err(warn_msg);
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                let err_msg = format!("Lỗi theo dõi tiến trình '{}': {}", program, e);
                log_entry("WARN", &err_msg);
                return Err(err_msg);
            }
        }
    }
}

/// Chạy lệnh PowerShell ngầm với cờ bảo vệ chống hiện cửa sổ và Timeout xác định
pub fn run_powershell_script(
    script: &str,
    timeout: Duration,
) -> Result<ProcessOutput, String> {
    let args = [
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ];
    run_command_with_timeout("powershell", &args, timeout)
}

/// Chạy lệnh schtasks.exe ngầm với cờ CREATE_NO_WINDOW và Timeout 10s
pub fn run_schtasks(
    args: &[&str],
    timeout: Duration,
) -> Result<ProcessOutput, String> {
    run_command_with_timeout("schtasks", args, timeout)
}
