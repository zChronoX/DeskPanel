use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_uint};
use std::path::Path;
use windows::core::{s, PCSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

type NvmlDevice = *mut std::ffi::c_void;

#[repr(C)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NvmlProcessInfoV2 {
    pid: c_uint,
    _pad: u32,
    used_gpu_memory: u64,
    gpu_instance_id: u32,
    compute_instance_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NvmlProcessInfoV1 {
    pid: c_uint,
    _pad: u32,
    used_gpu_memory: u64,
}

const NVML_ERROR_INSUFFICIENT_SIZE: c_int = 7;

type FnInit = unsafe extern "C" fn() -> c_int;
type FnGetHandleByIndex = unsafe extern "C" fn(c_uint, *mut NvmlDevice) -> c_int;
type FnGetName = unsafe extern "C" fn(NvmlDevice, *mut c_char, c_uint) -> c_int;
type FnGetUtilization = unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> c_int;
type FnGetMemory = unsafe extern "C" fn(NvmlDevice, *mut NvmlMemory) -> c_int;
type FnGetTemp = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnGetPower = unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> c_int;
type FnGetFan = unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> c_int;
type FnGetClock = unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> c_int;
type FnGetProcsV2 = unsafe extern "C" fn(NvmlDevice, *mut c_uint, *mut NvmlProcessInfoV2) -> c_int;
type FnGetProcsV1 = unsafe extern "C" fn(NvmlDevice, *mut c_uint, *mut NvmlProcessInfoV1) -> c_int;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GpuProcessEntry {
    pub n: String,
    pub mb: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GpuMetrics {
    pub name: String,
    pub load: Option<u32>,
    pub temp: Option<u32>,
    pub vram_used_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    pub power_w: Option<f32>,
    pub fan_pct: Option<u32>,
    pub clock_mhz: Option<u32>,
}

pub struct NvmlReader {
    _lib: HMODULE,
    dev: NvmlDevice,
    name: String,
    fn_util: FnGetUtilization,
    fn_mem: FnGetMemory,
    fn_temp: FnGetTemp,
    fn_power: FnGetPower,
    fn_fan: Option<FnGetFan>,
    fn_clock: Option<FnGetClock>,
    fn_gfx_procs_v2: Option<FnGetProcsV2>,
    fn_comp_procs_v2: Option<FnGetProcsV2>,
    fn_gfx_procs_v1: Option<FnGetProcsV1>,
}

unsafe impl Send for NvmlReader {}
unsafe impl Sync for NvmlReader {}

unsafe fn load_sym<T>(lib: HMODULE, sym: PCSTR) -> Option<T> {
    let p = GetProcAddress(lib, sym)?;
    Some(std::mem::transmute_copy(&p))
}

impl NvmlReader {
    pub fn try_new() -> Option<Self> {
        unsafe {
            let lib = LoadLibraryA(s!("nvml.dll")).ok()?;
            let init: FnInit = load_sym(lib, s!("nvmlInit_v2"))
                .or_else(|| load_sym(lib, s!("nvmlInit")))?;
            if init() != 0 {
                return None;
            }

            let get_handle: FnGetHandleByIndex = load_sym(lib, s!("nvmlDeviceGetHandleByIndex_v2"))
                .or_else(|| load_sym(lib, s!("nvmlDeviceGetHandleByIndex")))?;
            let mut dev: NvmlDevice = std::ptr::null_mut();
            if get_handle(0, &mut dev) != 0 || dev.is_null() {
                return None;
            }

            let mut name_str = "NVIDIA GPU".to_string();
            if let Some(get_name) = load_sym::<FnGetName>(lib, s!("nvmlDeviceGetName")) {
                let mut buf = [0i8; 96];
                if get_name(dev, buf.as_mut_ptr(), buf.len() as u32) == 0 {
                    name_str = CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
                }
            }

            Some(Self {
                _lib: lib,
                dev,
                name: name_str,
                fn_util: load_sym(lib, s!("nvmlDeviceGetUtilizationRates"))?,
                fn_mem: load_sym(lib, s!("nvmlDeviceGetMemoryInfo"))?,
                fn_temp: load_sym(lib, s!("nvmlDeviceGetTemperature"))?,
                fn_power: load_sym(lib, s!("nvmlDeviceGetPowerUsage"))?,
                fn_fan: load_sym(lib, s!("nvmlDeviceGetFanSpeed")),
                fn_clock: load_sym(lib, s!("nvmlDeviceGetClockInfo")),
                fn_gfx_procs_v2: load_sym(lib, s!("nvmlDeviceGetGraphicsRunningProcesses_v3"))
                    .or_else(|| load_sym(lib, s!("nvmlDeviceGetGraphicsRunningProcesses_v2"))),
                fn_comp_procs_v2: load_sym(lib, s!("nvmlDeviceGetComputeRunningProcesses_v3"))
                    .or_else(|| load_sym(lib, s!("nvmlDeviceGetComputeRunningProcesses_v2"))),
                fn_gfx_procs_v1: load_sym(lib, s!("nvmlDeviceGetGraphicsRunningProcesses")),
            })
        }
    }

    fn pid_clean_name(pid: u32) -> String {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return format!("PID {}", pid);
            };
            let mut buf = [0u16; 260];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(h);
            if ok.is_err() || len == 0 {
                return format!("PID {}", pid);
            }
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            let stem = Path::new(&full)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&full);
            let s: String = stem.chars().take(20).collect();
            if s.is_empty() { format!("PID {}", pid) } else { s }
        }
    }

    pub fn top_vram_processes(&self, limit: usize) -> Vec<GpuProcessEntry> {
        let mut by_pid: HashMap<u32, u64> = HashMap::new();
        unsafe {
            let mut query_v2 = |func: Option<FnGetProcsV2>| {
                let Some(f) = func else { return };
                let mut count: c_uint = 0;
                let rc = f(self.dev, &mut count, std::ptr::null_mut());
                if rc != NVML_ERROR_INSUFFICIENT_SIZE || count == 0 {
                    return;
                }
                let cap = (count as usize + 8).min(256);
                let mut buf = vec![NvmlProcessInfoV2::default(); cap];
                let mut n = cap as c_uint;
                if f(self.dev, &mut n, buf.as_mut_ptr()) == 0 {
                    for info in buf.into_iter().take(n as usize) {
                        if info.pid == 0 || info.used_gpu_memory == u64::MAX {
                            continue;
                        }
                        let e = by_pid.entry(info.pid).or_insert(0);
                        *e = (*e).max(info.used_gpu_memory);
                    }
                }
            };

            if self.fn_gfx_procs_v2.is_some() {
                query_v2(self.fn_gfx_procs_v2);
                query_v2(self.fn_comp_procs_v2);
            } else if let Some(f1) = self.fn_gfx_procs_v1 {
                let mut count: c_uint = 0;
                if f1(self.dev, &mut count, std::ptr::null_mut()) == NVML_ERROR_INSUFFICIENT_SIZE && count > 0 {
                    let cap = (count as usize + 8).min(256);
                    let mut buf = vec![NvmlProcessInfoV1::default(); cap];
                    let mut n = cap as c_uint;
                    if f1(self.dev, &mut n, buf.as_mut_ptr()) == 0 {
                        for info in buf.into_iter().take(n as usize) {
                            if info.pid == 0 || info.used_gpu_memory == u64::MAX {
                                continue;
                            }
                            let e = by_pid.entry(info.pid).or_insert(0);
                            *e = (*e).max(info.used_gpu_memory);
                        }
                    }
                }
            }
        }

        let mut by_name: HashMap<String, u64> = HashMap::new();
        for (pid, bytes) in by_pid {
            let mb = bytes / (1024 * 1024);
            if mb == 0 {
                continue;
            }
            let name = Self::pid_clean_name(pid);
            let e = by_name.entry(name).or_insert(0);
            *e = e.saturating_add(mb);
        }

        let mut list: Vec<GpuProcessEntry> = by_name
            .into_iter()
            .map(|(n, mb)| GpuProcessEntry { n, mb: mb as u32 })
            .collect();
        list.sort_by(|a, b| b.mb.cmp(&a.mb).then_with(|| a.n.cmp(&b.n)));
        list.truncate(limit);
        list
    }

    pub fn read(&self) -> GpuMetrics {
        unsafe {
            let mut util = NvmlUtilization { gpu: 0, memory: 0 };
            let load = if (self.fn_util)(self.dev, &mut util) == 0 {
                Some(util.gpu)
            } else {
                None
            };

            let mut mem = NvmlMemory { total: 0, free: 0, used: 0 };
            let (vram_used_mb, vram_total_mb) = if (self.fn_mem)(self.dev, &mut mem) == 0 {
                (Some(mem.used / (1024 * 1024)), Some(mem.total / (1024 * 1024)))
            } else {
                (None, None)
            };

            let mut temp_v: c_uint = 0;
            let temp = if (self.fn_temp)(self.dev, 0, &mut temp_v) == 0 {
                Some(temp_v)
            } else {
                None
            };

            let mut mw: c_uint = 0;
            let power_w = if (self.fn_power)(self.dev, &mut mw) == 0 {
                Some(((mw as f32) / 100.0).round() / 10.0)
            } else {
                None
            };

            let fan_pct = self.fn_fan.and_then(|f| {
                let mut v: c_uint = 0;
                if f(self.dev, &mut v) == 0 { Some(v) } else { None }
            });

            let clock_mhz = self.fn_clock.and_then(|f| {
                let mut v: c_uint = 0;
                // NVML_CLOCK_GRAPHICS = 0
                if f(self.dev, 0, &mut v) == 0 { Some(v) } else { None }
            });

            GpuMetrics {
                name: self.name.clone(),
                load,
                temp,
                vram_used_mb,
                vram_total_mb,
                power_w,
                fan_pct,
                clock_mhz,
            }
        }
    }
}
