use std::time::Duration;

use super::registry_helper::{read_registry_snapshot, set_registry_dword};
use crate::core::logger::log_entry;

#[cfg(windows)]
mod scm {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{
        ERROR_INSUFFICIENT_BUFFER, ERROR_SERVICE_ALREADY_RUNNING,
    };
    use windows::Win32::System::Services::{
        ChangeServiceConfigW, CloseServiceHandle, ENUM_SERVICE_TYPE, OpenSCManagerW,
        OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfigW, QueryServiceStatusEx,
        SC_HANDLE, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_CHANGE_CONFIG,
        SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_ERROR, SERVICE_NO_CHANGE,
        SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START,
        SERVICE_START_PENDING, SERVICE_START_TYPE, SERVICE_STATUS_PROCESS,
        SERVICE_STOP_PENDING, SERVICE_STOPPED, StartServiceW,
    };
    use windows::core::{HRESULT, PCWSTR};

    struct ScHandleGuard(SC_HANDLE);

    impl Drop for ScHandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = CloseServiceHandle(self.0);
                }
            }
        }
    }

    fn to_wide_null(value: &str) -> Vec<u16> {
        OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn open_sc_manager(desired_access: u32) -> Result<ScHandleGuard, String> {
        let handle = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), desired_access) }
            .map_err(|e| format!("Không thể kết nối Service Control Manager: {}", e))?;
        Ok(ScHandleGuard(handle))
    }

    fn open_service(
        scm: &ScHandleGuard,
        service_name: &str,
        desired_access: u32,
    ) -> Result<ScHandleGuard, String> {
        let wide_name = to_wide_null(service_name);
        let handle = unsafe { OpenServiceW(scm.0, PCWSTR(wide_name.as_ptr()), desired_access) }
            .map_err(|e| format!("Không thể mở dịch vụ '{}': {}", service_name, e))?;
        Ok(ScHandleGuard(handle))
    }

    fn query_status_process(
        service: &ScHandleGuard,
        service_name: &str,
    ) -> Result<SERVICE_STATUS_PROCESS, String> {
        let mut status = SERVICE_STATUS_PROCESS::default();
        let mut bytes_needed: u32 = 0;
        let status_bytes = unsafe {
            std::slice::from_raw_parts_mut(
                (&mut status as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
                std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
            )
        };
        unsafe {
            QueryServiceStatusEx(
                service.0,
                SC_STATUS_PROCESS_INFO,
                Some(status_bytes),
                &mut bytes_needed,
            )
        }
        .map_err(|e| format!("Không thể đọc trạng thái dịch vụ '{}': {}", service_name, e))?;
        Ok(status)
    }

    pub fn query_service_start_type(service_name: &str) -> Result<u32, String> {
        let scm = open_sc_manager(SC_MANAGER_CONNECT)?;
        let service = open_service(&scm, service_name, SERVICE_QUERY_CONFIG)?;

        let mut bytes_needed: u32 = 0;
        let first_call = unsafe { QueryServiceConfigW(service.0, None, 0, &mut bytes_needed) };
        if let Err(err) = first_call {
            if err.code() != HRESULT::from_win32(ERROR_INSUFFICIENT_BUFFER.0) {
                return Err(format!(
                    "Lỗi đọc kích thước cấu hình dịch vụ '{}': {}",
                    service_name, err
                ));
            }
        }

        if bytes_needed == 0 {
            return Err(format!(
                "Dữ liệu cấu hình dịch vụ '{}' không hợp lệ.",
                service_name
            ));
        }

        // Căn chỉnh theo u64 để đảm bảo alignment cho QUERY_SERVICE_CONFIGW trên x64.
        let word_count = (bytes_needed as usize).div_ceil(std::mem::size_of::<u64>());
        let mut buffer = vec![0u64; word_count];
        let buf_size = (buffer.len() * std::mem::size_of::<u64>()) as u32;
        let cfg_ptr = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();

        unsafe {
            QueryServiceConfigW(service.0, Some(cfg_ptr), buf_size, &mut bytes_needed)
        }
        .map_err(|e| format!("Lỗi đọc cấu hình dịch vụ '{}': {}", service_name, e))?;

        let start_type = unsafe { (*cfg_ptr).dwStartType.0 };
        Ok(start_type)
    }

    pub fn set_service_start_type(service_name: &str, start_type: u32) -> Result<(), String> {
        let scm = open_sc_manager(SC_MANAGER_CONNECT)?;
        let service = open_service(&scm, service_name, SERVICE_CHANGE_CONFIG)?;

        unsafe {
            ChangeServiceConfigW(
                service.0,
                ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                SERVICE_START_TYPE(start_type),
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                PCWSTR::null(),
                PCWSTR::null(),
                None,
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
            )
        }
        .map_err(|e| {
            format!(
                "Không thể cập nhật Startup Type cho dịch vụ '{}': {}",
                service_name, e
            )
        })?;

        Ok(())
    }

    pub fn start_service(service_name: &str, timeout: Duration) -> Result<(), String> {
        let scm = open_sc_manager(SC_MANAGER_CONNECT)?;
        let service = open_service(&scm, service_name, SERVICE_QUERY_STATUS | SERVICE_START)?;

        let deadline = Instant::now() + timeout;
        let mut status = query_status_process(&service, service_name)?;
        if status.dwCurrentState == SERVICE_RUNNING {
            return Ok(());
        }

        while status.dwCurrentState == SERVICE_STOP_PENDING {
            if Instant::now() >= deadline {
                return Err(format!(
                    "Dịch vụ '{}' đang dừng quá thời gian chờ.",
                    service_name
                ));
            }
            thread::sleep(Duration::from_millis(120));
            status = query_status_process(&service, service_name)?;
        }

        if status.dwCurrentState == SERVICE_RUNNING {
            return Ok(());
        }

        if status.dwCurrentState != SERVICE_START_PENDING {
            if let Err(err) = unsafe { StartServiceW(service.0, None) } {
                if err.code() != HRESULT::from_win32(ERROR_SERVICE_ALREADY_RUNNING.0) {
                    return Err(format!(
                        "Không thể khởi chạy dịch vụ '{}': {}",
                        service_name, err
                    ));
                }
            }
        }

        loop {
            status = query_status_process(&service, service_name)?;
            if status.dwCurrentState == SERVICE_RUNNING {
                return Ok(());
            }
            if status.dwCurrentState == SERVICE_STOPPED {
                return Err(format!(
                    "Dịch vụ '{}' đã dừng ngay sau khi gửi lệnh khởi chạy.",
                    service_name
                ));
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "Hết thời gian chờ dịch vụ '{}' chuyển sang trạng thái Running.",
                    service_name
                ));
            }
            thread::sleep(Duration::from_millis(150));
        }
    }

    pub fn ensure_service_manual_and_start(
        service_name: &str,
        timeout: Duration,
    ) -> Result<(), String> {
        let start_type = query_service_start_type(service_name)?;
        if start_type == SERVICE_DISABLED.0 {
            set_service_start_type(service_name, SERVICE_DEMAND_START.0)?;
            super::log_entry(
                "INFO",
                &format!(
                    "Đã chuyển dịch vụ '{}' từ Disabled sang Manual (SERVICE_DEMAND_START) qua SCM.",
                    service_name
                ),
            );
        }

        start_service(service_name, timeout)?;
        super::log_entry(
            "INFO",
            &format!("Đã khởi chạy dịch vụ '{}' qua WinAPI SCM.", service_name),
        );
        Ok(())
    }
}

/// Đọc loại khởi động (Start Type) của Windows Service qua Registry trực tiếp
/// 2 = Automatic, 3 = Manual, 4 = Disabled
pub fn get_service_start_type(service_name: &str) -> (bool, Option<String>) {
    let subkey = format!(r"SYSTEM\CurrentControlSet\Services\{}", service_name);
    let (existed, val, _) = read_registry_snapshot("HKLM", &subkey, "Start");
    (existed, val)
}

/// Chỉnh sửa Start Type của Windows Service an toàn và trực tiếp bằng Registry
pub fn set_service_start_type(
    service_name: &str,
    start_type: u32,
    dry_run: bool,
) -> Result<(), String> {
    let type_str = match start_type {
        2 => "Automatic (Tự động)",
        3 => "Manual (Thủ công)",
        4 => "Disabled (Vô hiệu hóa)",
        _ => "Custom",
    };

    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!(
                "[Dry-Run] Thiết lập dịch vụ '{}' -> Start = {} ({})",
                service_name, start_type, type_str
            ),
        );
        return Ok(());
    }

    let subkey = format!(r"SYSTEM\CurrentControlSet\Services\{}", service_name);
    set_registry_dword("HKLM", &subkey, "Start", start_type, false)?;

    log_entry(
        "INFO",
        &format!(
            "Đã cấu hình dịch vụ '{}' thành công: Start = {} ({})",
            service_name, start_type, type_str
        ),
    );

    Ok(())
}

/// Khôi phục trạng thái Service từ bản sao lưu
pub fn restore_service_entry(
    service_name: &str,
    original_start_type: &str,
    dry_run: bool,
) -> Result<(), String> {
    if let Ok(dw) = original_start_type.parse::<u32>() {
        set_service_start_type(service_name, dw, dry_run)?;
    }
    Ok(())
}

/// Đọc Startup Type của Windows Service trực tiếp qua WinAPI SCM (QueryServiceConfigW)
pub fn query_service_start_type_scm(service_name: &str) -> Result<u32, String> {
    #[cfg(windows)]
    {
        scm::query_service_start_type(service_name)
    }

    #[cfg(not(windows))]
    {
        let _ = service_name;
        Err("WinAPI SCM chỉ hỗ trợ trên Windows.".to_string())
    }
}

/// Cập nhật Startup Type của Windows Service trực tiếp qua WinAPI SCM (ChangeServiceConfigW)
pub fn set_service_start_type_scm(service_name: &str, start_type: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        scm::set_service_start_type(service_name, start_type)
    }

    #[cfg(not(windows))]
    {
        let _ = (service_name, start_type);
        Err("WinAPI SCM chỉ hỗ trợ trên Windows.".to_string())
    }
}

/// Khởi chạy Windows Service trực tiếp qua WinAPI SCM (StartServiceW)
pub fn start_service_scm(service_name: &str, timeout: Duration) -> Result<(), String> {
    #[cfg(windows)]
    {
        scm::start_service(service_name, timeout)
    }

    #[cfg(not(windows))]
    {
        let _ = (service_name, timeout);
        Err("WinAPI SCM chỉ hỗ trợ trên Windows.".to_string())
    }
}

/// Nếu dịch vụ đang ở chế độ Disabled (4), chuyển sang Manual (SERVICE_DEMAND_START = 3)
/// rồi khởi chạy dịch vụ bằng WinAPI SCM thuần.
pub fn ensure_service_manual_and_start(
    service_name: &str,
    timeout: Duration,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        scm::ensure_service_manual_and_start(service_name, timeout)
    }

    #[cfg(not(windows))]
    {
        let _ = (service_name, timeout);
        Err("WinAPI SCM chỉ hỗ trợ trên Windows.".to_string())
    }
}
