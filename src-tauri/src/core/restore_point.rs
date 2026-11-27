use chrono::{FixedOffset, Local, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use super::logger::{get_logs_dir, log_entry};
use crate::winapi::admin::is_process_elevated;
use crate::winapi::registry_helper::{
    delete_registry_value_if_exists, read_registry_snapshot, registry_key_exists,
    set_registry_dword,
};
use crate::winapi::service_helper::{
    ensure_service_manual_and_start, get_service_start_type, query_service_start_type_scm,
};

const POLICY_SYSTEM_RESTORE_KEY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\SystemRestore";
const SYSTEM_RESTORE_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore";
const SYSTEM_RESTORE_CFG_KEY: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore\Cfg";
const SERVICE_START_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePointStatus {
    pub rstrui_exists: bool,
    pub srclient_exists: bool,
    pub policy_blocked: bool,
    pub policy_disable_sr: bool,
    pub policy_disable_config: bool,
    pub vss_start_type: Option<u32>,
    pub vss_disabled: bool,
    pub swprv_start_type: Option<u32>,
    pub swprv_disabled: bool,
    pub system_protection_enabled: bool,
    pub is_healthy: bool,
    pub summary_vi: String,
    pub summary_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixRestoreResult {
    pub success: bool,
    pub rstrui_missing: bool,
    pub status: RestorePointStatus,
    pub message_vi: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePointEntry {
    pub sequence_number: u32,
    pub description: String,
    pub creation_time: String,
    pub restore_point_type: String,
}

fn get_system_root() -> PathBuf {
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    PathBuf::from(sys_root)
}

fn get_rstrui_path() -> PathBuf {
    get_system_root().join("System32").join("rstrui.exe")
}

fn get_srclient_path() -> PathBuf {
    get_system_root().join("System32").join("srclient.dll")
}

fn map_restore_point_type(code: Option<u32>) -> String {
    match code {
        Some(0) => "Cài đặt ứng dụng".to_string(),
        Some(1) => "Gỡ cài đặt".to_string(),
        Some(10) => "Cài Driver".to_string(),
        Some(12) => "Thay đổi cấu hình".to_string(),
        Some(13) => "Thao tác bị hủy".to_string(),
        _ => "Hệ thống".to_string(),
    }
}

fn parse_cim_datetime_to_local(cim: &str) -> String {
    let trimmed = cim.trim();
    if trimmed.len() >= 14 {
        if let Ok(naive) = NaiveDateTime::parse_from_str(&trimmed[..14], "%Y%m%d%H%M%S") {
            let offset_secs = trimmed[14..]
                .rfind(['+', '-'])
                .and_then(|rel_idx| {
                    let tz_part = &trimmed[14 + rel_idx..];
                    if tz_part.len() < 4 {
                        return None;
                    }
                    let sign = match &tz_part[..1] {
                        "-" => -1i32,
                        "+" => 1i32,
                        _ => return None,
                    };
                    let mins = tz_part[1..4].parse::<i32>().ok()?;
                    Some(sign * mins * 60)
                });

            if let Some(secs) = offset_secs {
                if let Some(fixed) = FixedOffset::east_opt(secs) {
                    if let Some(dt) = fixed.from_local_datetime(&naive).single() {
                        return dt
                            .with_timezone(&Local)
                            .format("%Y-%m-%d %H:%M:%S")
                            .to_string();
                    }
                }
            }
            return naive.format("%Y-%m-%d %H:%M:%S").to_string();
        }
    }
    trimmed.to_string()
}

fn encode_description_utf16(description: &str) -> [u16; 256] {
    let mut buf = [0u16; 256];
    let mut units: Vec<u16> = description.encode_utf16().take(255).collect();
    if units.len() == 255 && matches!(units.last().copied(), Some(u) if (0xD800..=0xDBFF).contains(&u))
    {
        units.pop();
    }
    for (dst, src) in buf.iter_mut().zip(units.iter().copied()) {
        *dst = src;
    }
    buf
}

#[cfg(windows)]
mod native {
    use std::mem::ManuallyDrop;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_DISK_FULL, ERROR_SERVICE_DISABLED, FreeLibrary, GetLastError,
        HMODULE, RPC_E_CHANGED_MODE, RPC_E_TOO_LATE, S_FALSE, S_OK, VARIANT_BOOL, VARIANT_FALSE,
        VARIANT_TRUE,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoInitializeSecurity, CoSetProxyBlanket, CoUninitialize, EOAC_NONE,
        RPC_C_AUTHN_LEVEL_CALL, RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE,
    };
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::Win32::System::Restore::{
        BEGIN_SYSTEM_CHANGE, END_SYSTEM_CHANGE, MODIFY_SETTINGS, RESTOREPOINTINFOW,
        STATEMGRSTATUS,
    };
    use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
    use windows::Win32::System::Variant::{
        VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BOOL, VT_BSTR, VT_EMPTY, VT_I2,
        VT_I4, VT_NULL, VT_UI2, VT_UI4, VariantClear,
    };
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, IWbemServices, WBEM_E_ACCESS_DENIED,
        WBEM_E_INVALID_CLASS, WBEM_E_NOT_FOUND, WBEM_FLAG_FORWARD_ONLY,
        WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE, WBEM_S_TIMEDOUT, WbemLocator,
    };
    use windows::core::{BOOL, BSTR, PCWSTR, s, w};

    use super::{
        RestorePointEntry, get_system_root, log_entry, map_restore_point_type,
        parse_cim_datetime_to_local,
    };

    const WMI_QUERY_TIMEOUT_MS: i32 = 15_000;

    type SrSetRestorePointWFn =
        unsafe extern "system" fn(*const RESTOREPOINTINFOW, *mut STATEMGRSTATUS) -> BOOL;

    struct LoadedLibrary(HMODULE);

    impl Drop for LoadedLibrary {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = FreeLibrary(self.0);
                }
            }
        }
    }

    fn load_srclient_dll() -> Result<LoadedLibrary, String> {
        let dll_path = get_system_root().join("System32").join("srclient.dll");
        let wide_path: Vec<u16> = dll_path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let module = unsafe { LoadLibraryW(PCWSTR(wide_path.as_ptr())) }.map_err(|e| {
            format!(
                "Không thể nạp thư viện hệ thống srclient.dll (bản Windows Custom có thể đã cắt bỏ System Restore): {}",
                e
            )
        })?;

        Ok(LoadedLibrary(module))
    }

    pub fn create_restore_point_srclient(description: &str) -> Result<i64, String> {
        let lib = load_srclient_dll()?;
        let proc = unsafe { GetProcAddress(lib.0, s!("SRSetRestorePointW")) }.ok_or_else(|| {
            "Không tìm thấy hàm SRSetRestorePointW trong srclient.dll.".to_string()
        })?;

        let sr_set_restore_point: SrSetRestorePointWFn = unsafe { std::mem::transmute(proc) };

        let mut begin_info = RESTOREPOINTINFOW {
            dwEventType: BEGIN_SYSTEM_CHANGE,
            dwRestorePtType: MODIFY_SETTINGS,
            llSequenceNumber: 0,
            szDescription: super::encode_description_utf16(description),
        };
        let mut status = STATEMGRSTATUS::default();

        let ok = unsafe { sr_set_restore_point(&begin_info, &mut status) };
        if !ok.as_bool() {
            let err_code = if status.nStatus.0 != 0 {
                status.nStatus.0
            } else {
                unsafe { GetLastError().0 }
            };
            let os_err = std::io::Error::from_raw_os_error(err_code as i32);
            let detail = if err_code == ERROR_SERVICE_DISABLED.0 {
                "Dịch vụ hoặc System Protection đang bị tắt trên ổ C: (ERROR_SERVICE_DISABLED)."
                    .to_string()
            } else if err_code == ERROR_ACCESS_DENIED.0 {
                "Thiếu quyền Quản trị viên để tạo điểm khôi phục (ERROR_ACCESS_DENIED).".to_string()
            } else if err_code == ERROR_DISK_FULL.0 {
                "Ổ đĩa hệ thống không đủ dung lượng trống để tạo điểm khôi phục (ERROR_DISK_FULL)."
                    .to_string()
            } else {
                format!("Mã lỗi Win32 {}: {}", err_code, os_err)
            };
            return Err(detail);
        }

        // Kết thúc phiên thay đổi hệ thống để chốt Restore Point ngay lập tức
        let seq = status.llSequenceNumber;
        begin_info.dwEventType = END_SYSTEM_CHANGE;
        begin_info.llSequenceNumber = seq;
        begin_info.szDescription = [0u16; 256];

        let mut end_status = STATEMGRSTATUS::default();
        let end_ok = unsafe { sr_set_restore_point(&begin_info, &mut end_status) };
        if !end_ok.as_bool() {
            let end_code = end_status.nStatus.0;
            log_entry(
                "WARN",
                &format!(
                    "SRSetRestorePointW (END_SYSTEM_CHANGE) cảnh báo mã trạng thái: {}",
                    end_code
                ),
            );
        }

        Ok(seq)
    }

    struct ComGuard {
        should_uninit: bool,
    }

    impl ComGuard {
        fn init() -> Result<Self, String> {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr == S_OK || hr == S_FALSE {
                Ok(Self {
                    should_uninit: true,
                })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self {
                    should_uninit: false,
                })
            } else {
                Err(format!("Không thể khởi tạo COM (CoInitializeEx): {}", hr.message()))
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe { CoUninitialize() };
            }
        }
    }

    struct OwnedVariant(VARIANT);

    impl OwnedVariant {
        fn empty() -> Self {
            Self(VARIANT::default())
        }

        fn from_bstr(value: &str) -> Self {
            Self(VARIANT {
                Anonymous: VARIANT_0 {
                    Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                        vt: VT_BSTR,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: VARIANT_0_0_0 {
                            bstrVal: ManuallyDrop::new(BSTR::from(value)),
                        },
                    }),
                },
            })
        }

        fn from_bool(value: bool) -> Self {
            let bool_val: VARIANT_BOOL = if value { VARIANT_TRUE } else { VARIANT_FALSE };
            Self(VARIANT {
                Anonymous: VARIANT_0 {
                    Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                        vt: VT_BOOL,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: VARIANT_0_0_0 { boolVal: bool_val },
                    }),
                },
            })
        }

        fn as_mut_ptr(&mut self) -> *mut VARIANT {
            &mut self.0
        }

        fn as_u32(&self) -> Option<u32> {
            unsafe {
                let inner = &self.0.Anonymous.Anonymous;
                match inner.vt {
                    VT_EMPTY | VT_NULL => None,
                    VT_I4 => u32::try_from(inner.Anonymous.lVal).ok(),
                    VT_UI4 => Some(inner.Anonymous.ulVal),
                    VT_I2 => u32::try_from(inner.Anonymous.iVal).ok(),
                    VT_UI2 => Some(u32::from(inner.Anonymous.uiVal)),
                    _ => None,
                }
            }
        }

        fn as_string(&self) -> Option<String> {
            unsafe {
                let inner = &self.0.Anonymous.Anonymous;
                match inner.vt {
                    VT_EMPTY | VT_NULL => None,
                    VT_BSTR => String::try_from(&*inner.Anonymous.bstrVal).ok(),
                    _ => None,
                }
            }
        }
    }

    impl Drop for OwnedVariant {
        fn drop(&mut self) {
            unsafe {
                let _ = VariantClear(&mut self.0);
            }
        }
    }

    fn connect_wmi_default() -> Result<(ComGuard, IWbemServices), String> {
        let guard = ComGuard::init()?;

        if let Err(err) = unsafe {
            CoInitializeSecurity(
                None,
                -1,
                None,
                None,
                RPC_C_AUTHN_LEVEL_DEFAULT,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
                None,
            )
        } {
            if err.code() != RPC_E_TOO_LATE {
                return Err(format!("Lỗi thiết lập bảo mật COM: {}", err));
            }
        }

        let locator: IWbemLocator =
            unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| format!("Không thể khởi tạo WbemLocator: {}", e))?;

        let namespace = BSTR::from(r"root\default");
        let empty = BSTR::new();
        let services = unsafe {
            locator.ConnectServer(&namespace, &empty, &empty, &empty, 0, &empty, None)
        }
        .map_err(|e| format!(r"Không thể kết nối WMI root\default: {}", e))?;

        unsafe {
            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
        }
        .map_err(|e| format!("Không thể thiết lập CoSetProxyBlanket cho WMI: {}", e))?;

        Ok((guard, services))
    }

    pub fn enable_system_protection_wmi(drive: &str) -> Result<(), String> {
        let (_guard, services) = connect_wmi_default()?;
        let class_name = BSTR::from("SystemRestore");
        let method_name = BSTR::from("Enable");

        let mut class_obj: Option<IWbemClassObject> = None;
        unsafe {
            services.GetObject(
                &class_name,
                WBEM_GENERIC_FLAG_TYPE(0),
                None,
                Some(&mut class_obj),
                None,
            )
        }
        .map_err(|e| format!("Không thể mở lớp WMI SystemRestore: {}", e))?;

        let class_obj = class_obj
            .ok_or_else(|| "Lớp WMI SystemRestore trả về rỗng.".to_string())?;

        let mut in_sig: Option<IWbemClassObject> = None;
        unsafe {
            class_obj.GetMethod(w!("Enable"), 0, &mut in_sig, std::ptr::null_mut())
        }
        .map_err(|e| format!("Không thể đọc định nghĩa hàm SystemRestore.Enable: {}", e))?;

        let in_sig = in_sig
            .ok_or_else(|| "Chữ ký đầu vào SystemRestore.Enable không tồn tại.".to_string())?;

        let in_params = unsafe { in_sig.SpawnInstance(0) }
            .map_err(|e| format!("Không thể tạo tham số WMI cho Enable: {}", e))?;

        let drive_var = OwnedVariant::from_bstr(drive);
        unsafe { in_params.Put(w!("Drive"), 0, &drive_var.0, 0) }
            .map_err(|e| format!("Lỗi gán tham số Drive cho WMI Enable: {}", e))?;

        let wait_var = OwnedVariant::from_bool(true);
        unsafe { in_params.Put(w!("WaitTillEnabled"), 0, &wait_var.0, 0) }
            .map_err(|e| format!("Lỗi gán tham số WaitTillEnabled cho WMI Enable: {}", e))?;

        let mut out_params: Option<IWbemClassObject> = None;
        unsafe {
            services.ExecMethod(
                &class_name,
                &method_name,
                WBEM_GENERIC_FLAG_TYPE(0),
                None,
                &in_params,
                Some(&mut out_params),
                None,
            )
        }
        .map_err(|e| format!("Lỗi thực thi WMI SystemRestore.Enable: {}", e))?;

        if let Some(out) = out_params {
            let mut ret_var = OwnedVariant::empty();
            if unsafe { out.Get(w!("ReturnValue"), 0, ret_var.as_mut_ptr(), None, None) }.is_ok()
            {
                if let Some(ret_code) = ret_var.as_u32() {
                    if ret_code != 0 {
                        let os_err = std::io::Error::from_raw_os_error(ret_code as i32);
                        return Err(format!(
                            "SystemRestore.Enable trả về mã lỗi Win32 {}: {}",
                            ret_code, os_err
                        ));
                    }
                }
            }
        }

        Ok(())
    }

    fn read_wmi_u32(obj: &IWbemClassObject, name: PCWSTR) -> Option<u32> {
        let mut var = OwnedVariant::empty();
        unsafe { obj.Get(name, 0, var.as_mut_ptr(), None, None) }.ok()?;
        var.as_u32()
    }

    fn read_wmi_string(obj: &IWbemClassObject, name: PCWSTR) -> Option<String> {
        let mut var = OwnedVariant::empty();
        unsafe { obj.Get(name, 0, var.as_mut_ptr(), None, None) }.ok()?;
        var.as_string()
    }

    pub fn list_restore_points_wmi() -> Result<Vec<RestorePointEntry>, String> {
        let (_guard, services) = match connect_wmi_default() {
            Ok(conn) => conn,
            Err(err) => {
                log_entry("WARN", &format!("Không thể kết nối WMI đọc Restore Point: {}", err));
                return Ok(Vec::new());
            }
        };

        let lang = BSTR::from("WQL");
        let query = BSTR::from(
            "SELECT SequenceNumber, Description, CreationTime, RestorePointType FROM SystemRestore",
        );

        let enumerator = match unsafe {
            services.ExecQuery(
                &lang,
                &query,
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
        } {
            Ok(e) => e,
            Err(e) => {
                if e.code().0 != WBEM_E_ACCESS_DENIED.0
                    && e.code().0 != WBEM_E_INVALID_CLASS.0
                    && e.code().0 != WBEM_E_NOT_FOUND.0
                {
                    log_entry("WARN", &format!("Truy vấn WMI SystemRestore thất bại: {}", e));
                }
                return Ok(Vec::new());
            }
        };

        let mut entries = Vec::new();
        loop {
            let mut objs: [Option<IWbemClassObject>; 1] = [None];
            let mut returned: u32 = 0;
            let hr = unsafe { enumerator.Next(WMI_QUERY_TIMEOUT_MS, &mut objs, &mut returned) };

            if hr.is_err() {
                if hr.0 != WBEM_E_ACCESS_DENIED.0
                    && hr.0 != WBEM_E_INVALID_CLASS.0
                    && hr.0 != WBEM_E_NOT_FOUND.0
                {
                    log_entry(
                        "WARN",
                        &format!("Lỗi duyệt kết quả WMI SystemRestore: {}", hr.message()),
                    );
                }
                break;
            }

            if hr.0 == WBEM_S_TIMEDOUT.0 {
                log_entry("WARN", "Truy vấn WMI SystemRestore vượt quá thời gian chờ.");
                break;
            }

            if returned > 0 {
                if let Some(obj) = objs[0].take() {
                    if let Some(sequence_number) = read_wmi_u32(&obj, w!("SequenceNumber")) {
                        let description = read_wmi_string(&obj, w!("Description"))
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| "Điểm khôi phục hệ thống".to_string());
                        let creation_time = read_wmi_string(&obj, w!("CreationTime"))
                            .map(|raw| parse_cim_datetime_to_local(&raw))
                            .unwrap_or_default();
                        let rp_type = read_wmi_u32(&obj, w!("RestorePointType"));

                        entries.push(RestorePointEntry {
                            sequence_number,
                            description,
                            creation_time,
                            restore_point_type: map_restore_point_type(rp_type),
                        });
                    }
                }
            }

            if hr == S_FALSE || returned == 0 {
                break;
            }
        }

        entries.sort_by(|a, b| b.sequence_number.cmp(&a.sequence_number));
        Ok(entries)
    }
}

#[cfg(not(windows))]
mod native {
    use super::RestorePointEntry;

    pub fn create_restore_point_srclient(_description: &str) -> Result<i64, String> {
        Err("Tính năng System Restore chỉ hỗ trợ trên Windows.".to_string())
    }

    pub fn enable_system_protection_wmi(_drive: &str) -> Result<(), String> {
        Err("Tính năng System Restore chỉ hỗ trợ trên Windows.".to_string())
    }

    pub fn list_restore_points_wmi() -> Result<Vec<RestorePointEntry>, String> {
        Ok(Vec::new())
    }
}

fn parse_dword_flag(val: Option<String>) -> bool {
    val.and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) != 0
}

fn query_service_start_type_prefer_scm(service_name: &str) -> Option<u32> {
    query_service_start_type_scm(service_name)
        .ok()
        .or_else(|| {
            let (_, reg_val) = get_service_start_type(service_name);
            reg_val.and_then(|v| v.parse::<u32>().ok())
        })
}

/// Tạo điểm khôi phục hệ thống (Windows System Restore Point) trước khi thực thi
/// Chạy theo cơ chế lỗi mềm (soft-fail) và trả về bool để UI hiển thị trung thực.
pub fn create_system_restore_point(description: &str, dry_run: bool) -> bool {
    if dry_run {
        log_entry(
            "DRY_RUN",
            &format!(
                "[Dry-Run] Mô phỏng tạo điểm khôi phục hệ thống: '{}'",
                description
            ),
        );
        return true;
    }

    log_entry(
        "INFO",
        &format!("Đang tạo điểm khôi phục hệ thống: '{}'...", description),
    );

    match native::create_restore_point_srclient(description) {
        Ok(seq) => {
            log_entry(
                "INFO",
                &format!(
                    "Đã tạo thành công điểm khôi phục hệ thống #{} qua srclient.dll: '{}'",
                    seq, description
                ),
            );
            true
        }
        Err(err) => {
            log_entry(
                "WARN",
                &format!(
                    "Không thể tạo điểm khôi phục Windows (có thể System Protection đang bị tắt trên ổ C): {}",
                    err
                ),
            );
            false
        }
    }
}

/// Kiểm tra toàn diện trạng thái Windows Restore Point (bao gồm nhận diện Windows Custom)
pub fn check_restore_point_status_sync() -> RestorePointStatus {
    let rstrui_exists = get_rstrui_path().exists();
    let srclient_exists = get_srclient_path().exists();

    let (_, disable_sr_val, _) =
        read_registry_snapshot("HKLM", POLICY_SYSTEM_RESTORE_KEY, "DisableSR");
    let (_, disable_cfg_val, _) =
        read_registry_snapshot("HKLM", POLICY_SYSTEM_RESTORE_KEY, "DisableConfig");

    let policy_disable_sr = parse_dword_flag(disable_sr_val);
    let policy_disable_config = parse_dword_flag(disable_cfg_val);
    let policy_blocked = policy_disable_sr || policy_disable_config;

    let vss_start_type = query_service_start_type_prefer_scm("VSS");
    let vss_disabled = vss_start_type == Some(4);

    let swprv_start_type = query_service_start_type_prefer_scm("swprv");
    let swprv_disabled = swprv_start_type == Some(4);

    // Kiểm tra System Protection trên ổ C: qua các khóa cấu hình SystemRestore
    let (_, rp_session_val, _) =
        read_registry_snapshot("HKLM", SYSTEM_RESTORE_KEY, "RPSessionInterval");
    let (_, rp_global_val, _) =
        read_registry_snapshot("HKLM", SYSTEM_RESTORE_KEY, "RPGlobalInterval");
    let (cfg_subkey_opened, disk_percent_val, _) =
        read_registry_snapshot("HKLM", SYSTEM_RESTORE_CFG_KEY, "DiskPercent");

    let rp_session_interval = rp_session_val
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let rp_global_ok = rp_global_val
        .and_then(|v| v.parse::<u32>().ok())
        .map(|v| v >= 1)
        .unwrap_or(true);
    let cfg_exists = cfg_subkey_opened || registry_key_exists("HKLM", SYSTEM_RESTORE_CFG_KEY);
    let has_cfg = cfg_exists && disk_percent_val.is_some();
    let system_protection_enabled =
        rp_session_interval >= 1 && rp_global_ok && has_cfg && !policy_blocked;

    let is_healthy = rstrui_exists
        && srclient_exists
        && !policy_blocked
        && !vss_disabled
        && !swprv_disabled
        && system_protection_enabled;

    let (summary_vi, summary_en) = if !rstrui_exists || !srclient_exists {
        (
            "Tính năng Khôi phục không hoạt động trên phiên bản Windows này do thiếu thành phần hệ thống.".to_string(),
            "System Restore is unavailable on this Windows build due to missing system components.".to_string(),
        )
    } else if policy_blocked || vss_disabled || swprv_disabled || !system_protection_enabled {
        (
            "Tính năng Điểm khôi phục Windows hiện đang bị tắt hoặc bị chặn bởi chính sách/dịch vụ.".to_string(),
            "Windows System Restore is currently disabled or blocked by policy/services.".to_string(),
        )
    } else {
        (
            "Windows System Restore đang hoạt động bình thường và sẵn sàng bảo vệ ổ đĩa C:.".to_string(),
            "Windows System Restore is healthy and actively protecting drive C:.".to_string(),
        )
    };

    RestorePointStatus {
        rstrui_exists,
        srclient_exists,
        policy_blocked,
        policy_disable_sr,
        policy_disable_config,
        vss_start_type,
        vss_disabled,
        swprv_start_type,
        swprv_disabled,
        system_protection_enabled,
        is_healthy,
        summary_vi,
        summary_en,
    }
}

/// Tự động sửa lỗi chính sách, dịch vụ VSS/swprv và bật System Protection cho ổ C:
pub fn fix_restore_point_issues_sync() -> Result<FixRestoreResult, String> {
    if !is_process_elevated() {
        return Err(
            "Cần chạy ứng dụng dưới quyền Quản trị viên (Administrator) để sửa lỗi và kích hoạt Khôi phục hệ thống."
                .to_string(),
        );
    }

    log_entry(
        "INFO",
        "Bắt đầu sửa lỗi cấu hình System Restore và dịch vụ VSS/swprv bằng WinAPI thuần...",
    );

    // 1. Gỡ bỏ chính sách chặn System Restore (nếu có) qua WinAPI Registry
    delete_registry_value_if_exists("HKLM", POLICY_SYSTEM_RESTORE_KEY, "DisableSR")?;
    delete_registry_value_if_exists("HKLM", POLICY_SYSTEM_RESTORE_KEY, "DisableConfig")?;

    // 2. Cho phép tạo nhiều điểm khôi phục liên tiếp trong 24h
    set_registry_dword(
        "HKLM",
        SYSTEM_RESTORE_KEY,
        "SystemRestorePointCreationFrequency",
        0,
        false,
    )?;

    // 3. Đưa dịch vụ VSS và swprv về Manual (SERVICE_DEMAND_START = 3) nếu đang Disabled rồi khởi chạy qua SCM
    let mut service_errors = Vec::new();
    for svc in ["VSS", "swprv"] {
        if let Err(err) = ensure_service_manual_and_start(svc, SERVICE_START_TIMEOUT) {
            log_entry("WARN", &format!("Cảnh báo dịch vụ {}: {}", svc, err));
            service_errors.push(err);
        }
    }

    // 4. Kiểm tra tệp hệ thống rstrui.exe và srclient.dll
    let rstrui_exists = get_rstrui_path().exists();
    let srclient_exists = get_srclient_path().exists();
    if !rstrui_exists || !srclient_exists {
        let status = check_restore_point_status_sync();
        log_entry(
            "WARN",
            "Không tìm thấy rstrui.exe hoặc srclient.dll khi sửa lỗi System Restore (Windows Custom).",
        );
        return Ok(FixRestoreResult {
            success: false,
            rstrui_missing: true,
            status,
            message_vi: "Tính năng Khôi phục không hoạt động trên phiên bản Windows này do thiếu thành phần hệ thống.".to_string(),
            message_en: "System Restore is unavailable on this Windows build due to missing system components.".to_string(),
        });
    }

    // 5. Kích hoạt System Protection trên ổ C: qua COM/WMI thuần (root\default -> SystemRestore.Enable)
    let enable_res = native::enable_system_protection_wmi(r"C:\");
    let status = check_restore_point_status_sync();

    if let Err(err_detail) = enable_res {
        if !status.is_healthy {
            let extra = if service_errors.is_empty() {
                String::new()
            } else {
                format!(" ({})", service_errors.join("; "))
            };
            log_entry(
                "WARN",
                &format!("WMI SystemRestore.Enable gặp lỗi: {}{}", err_detail, extra),
            );
            return Err(format!(
                "Không thể bật System Protection cho ổ C: {}{}",
                err_detail, extra
            ));
        }
    }

    log_entry(
        "INFO",
        "Đã sửa lỗi và kích hoạt Windows System Restore trên ổ C: thành công.",
    );

    Ok(FixRestoreResult {
        success: true,
        rstrui_missing: false,
        status,
        message_vi: "Đã mở khóa chính sách, khôi phục dịch vụ VSS/swprv và bật System Protection trên ổ C: thành công.".to_string(),
        message_en: "Policies unlocked, VSS/swprv services restored, and System Protection enabled on drive C:.".to_string(),
    })
}

fn resolve_restore_point_description(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        "Meya Debloat Restore Point".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Lấy danh sách các điểm khôi phục Windows hiện có trên máy qua COM/WMI thuần
pub fn list_restore_points_sync() -> Result<Vec<RestorePointEntry>, String> {
    if !get_rstrui_path().exists() || !get_srclient_path().exists() {
        return Ok(Vec::new());
    }

    native::list_restore_points_wmi()
}

/// Tạo điểm khôi phục hệ thống thủ công theo mô tả người dùng nhập (qua srclient.dll SRSetRestorePointW)
pub fn create_restore_point_manual_sync(description: String) -> Result<String, String> {
    if !is_process_elevated() {
        return Err(
            "Cần chạy ứng dụng dưới quyền Quản trị viên (Administrator) để tạo điểm khôi phục hệ thống."
                .to_string(),
        );
    }

    if !get_rstrui_path().exists() || !get_srclient_path().exists() {
        return Err(
            "Tính năng Khôi phục không hoạt động trên phiên bản Windows này do thiếu thành phần hệ thống."
                .to_string(),
        );
    }

    let final_desc = resolve_restore_point_description(&description);

    log_entry(
        "INFO",
        &format!("Người dùng tạo điểm khôi phục thủ công: '{}'", final_desc),
    );

    match native::create_restore_point_srclient(&final_desc) {
        Ok(seq) => {
            log_entry(
                "INFO",
                &format!(
                    "Tạo điểm khôi phục thủ công #{} thành công qua srclient.dll: '{}'",
                    seq, final_desc
                ),
            );
            Ok(format!(
                "Đã tạo thành công điểm khôi phục: '{}'",
                final_desc
            ))
        }
        Err(err) => {
            log_entry(
                "WARN",
                &format!("Tạo điểm khôi phục thủ công thất bại: {}", err),
            );
            Err(format!("Không thể tạo điểm khôi phục: {}", err))
        }
    }
}

/// Mở trình Khôi phục Hệ thống chuẩn của Windows (rstrui.exe)
pub fn open_system_restore_ui_sync() -> Result<(), String> {
    let rstrui_path = get_rstrui_path();
    if !rstrui_path.exists() {
        return Err(
            "Không tìm thấy tệp rstrui.exe (bản Windows Custom có thể đã cắt bỏ công cụ Khôi phục hệ thống)."
                .to_string(),
        );
    }

    Command::new(&rstrui_path)
        .spawn()
        .map_err(|e| format!("Không thể khởi chạy trình Khôi phục Windows: {}", e))?;

    log_entry("INFO", "Đã mở trình Khôi phục hệ thống Windows (rstrui.exe).");
    Ok(())
}

/// Mở thư mục chứa tệp nhật ký hoạt động cục bộ của Meya Debloat
pub fn open_logs_folder_sync() -> Result<(), String> {
    let logs_dir = get_logs_dir();
    let _ = std::fs::create_dir_all(&logs_dir);

    Command::new("explorer.exe")
        .arg(&logs_dir)
        .spawn()
        .map_err(|e| format!("Không thể mở thư mục nhật ký: {}", e))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        encode_description_utf16, map_restore_point_type, parse_cim_datetime_to_local,
        resolve_restore_point_description,
    };

    #[test]
    fn resolves_default_restore_point_name_when_blank() {
        assert_eq!(
            resolve_restore_point_description("   "),
            "Meya Debloat Restore Point"
        );
        assert_eq!(
            resolve_restore_point_description("  Trước khi cập nhật Driver  "),
            "Trước khi cập nhật Driver"
        );
    }

    #[test]
    fn encodes_utf16_description_within_limit_and_null_terminated() {
        let long_desc = "A".repeat(300);
        let buf = encode_description_utf16(&long_desc);
        assert_eq!(buf[255], 0);
        assert_eq!(buf[254], b'A' as u16);

        let vn = "Trước khi tối ưu hệ thống";
        let buf_vn = encode_description_utf16(vn);
        let len = buf_vn.iter().position(|&c| c == 0).unwrap();
        assert_eq!(String::from_utf16(&buf_vn[..len]).unwrap(), vn);
    }

    #[test]
    fn maps_restore_point_types_consistently() {
        assert_eq!(map_restore_point_type(Some(0)), "Cài đặt ứng dụng");
        assert_eq!(map_restore_point_type(Some(12)), "Thay đổi cấu hình");
        assert_eq!(map_restore_point_type(None), "Hệ thống");
    }

    #[test]
    fn parses_cim_datetime_gracefully() {
        let formatted = parse_cim_datetime_to_local("20261126072000.123456+000");
        assert_eq!(formatted.len(), 19);
        assert_eq!(&formatted[4..5], "-");
        assert_eq!(&formatted[10..11], " ");
        assert_eq!(parse_cim_datetime_to_local("invalid"), "invalid");
    }
}
