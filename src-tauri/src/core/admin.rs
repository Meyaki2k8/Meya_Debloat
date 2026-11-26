use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

#[cfg(windows)]
mod win32 {
    use std::os::raw::c_void;

    pub type HANDLE = *mut c_void;
    pub type BOOL = i32;
    pub type DWORD = u32;

    pub const TOKEN_QUERY: DWORD = 0x0008;
    pub const TOKEN_ELEVATION: u32 = 20;

    #[repr(C)]
    pub struct TOKEN_ELEVATION_STRUCT {
        pub token_is_elevated: DWORD,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn OpenProcessToken(
            process_handle: HANDLE,
            desired_access: DWORD,
            token_handle: *mut HANDLE,
        ) -> BOOL;

        pub fn GetTokenInformation(
            token_handle: HANDLE,
            token_information_class: u32,
            token_information: *mut c_void,
            token_information_length: DWORD,
            return_length: *mut DWORD,
        ) -> BOOL;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetCurrentProcess() -> HANDLE;
        pub fn CloseHandle(handle: HANDLE) -> BOOL;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        pub fn ShellExecuteW(
            hwnd: HANDLE,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }
}

/// Kiểm tra xem tiến trình hiện tại có đang chạy dưới quyền Administrator hay không
pub fn is_process_elevated() -> bool {
    #[cfg(windows)]
    unsafe {
        let process = win32::GetCurrentProcess();
        let mut token: win32::HANDLE = std::ptr::null_mut();

        if win32::OpenProcessToken(process, win32::TOKEN_QUERY, &mut token) == 0 {
            return false;
        }

        let mut elevation = win32::TOKEN_ELEVATION_STRUCT {
            token_is_elevated: 0,
        };
        let mut return_length: win32::DWORD = 0;

        let success = win32::GetTokenInformation(
            token,
            win32::TOKEN_ELEVATION,
            &mut elevation as *mut _ as *mut std::os::raw::c_void,
            std::mem::size_of::<win32::TOKEN_ELEVATION_STRUCT>() as win32::DWORD,
            &mut return_length,
        );

        win32::CloseHandle(token);

        if success != 0 {
            return elevation.token_is_elevated != 0;
        }

        false
    }

    #[cfg(not(windows))]
    {
        true
    }
}

/// Tự khởi động lại tiến trình với quyền Administrator qua Windows API ShellExecuteW (runas)
pub fn elevate_self() -> Result<(), String> {
    #[cfg(windows)]
    {
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Không thể xác định đường dẫn file thực thi: {}", e))?;

        let exe_path_wide: Vec<u16> = current_exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let operation_wide: Vec<u16> = OsStr::new("runas")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // Lấy các tham số ban đầu (bỏ qua args[0])
        let args: Vec<String> = std::env::args().skip(1).collect();
        let params_wide: Vec<u16> = if args.is_empty() {
            vec![0]
        } else {
            let combined = args.join(" ");
            OsStr::new(&combined)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        };

        unsafe {
            let res = win32::ShellExecuteW(
                std::ptr::null_mut(),
                operation_wide.as_ptr(),
                exe_path_wide.as_ptr(),
                if args.is_empty() {
                    std::ptr::null()
                } else {
                    params_wide.as_ptr()
                },
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            );

            // Giá trị trả về > 32 nghĩa là ShellExecuteW thành công
            if res > 32 {
                // Thoát app cũ ngay để app mới có quyền Admin thay thế
                std::process::exit(0);
            } else {
                return Err(format!(
                    "Yêu cầu nâng quyền Administrator bị từ chối hoặc thất bại (Mã lỗi: {}).",
                    res
                ));
            }
        }
    }

    #[cfg(not(windows))]
    {
        Ok(())
    }
}
