//! Optional, read-only NVIDIA telemetry. Loaded by the sampling thread on the GPU page only.
use super::*;
use windows_sys::Win32::System::LibraryLoader::*;
type Device = *mut std::ffi::c_void;
type Status = unsafe extern "C" fn() -> i32;
type Handle = unsafe extern "C" fn(u32, *mut Device) -> i32;
type Temp = unsafe extern "C" fn(Device, u32, *mut u32) -> i32;
type Fan = unsafe extern "C" fn(Device, *mut u32) -> i32;
struct Library(HMODULE);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}
pub struct Monitor {
    _lib: Library,
    stop: Status,
    device: Device,
    temp: Option<Temp>,
    fan: Option<Fan>,
}
impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe {
            (self.stop)();
        }
    }
}
impl Monitor {
    pub fn open() -> Option<Self> {
        unsafe {
            let h = LoadLibraryExW(w!("nvml.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if h.is_null() {
                return None;
            }
            let lib = Library(h);
            // NVML C ABI. Keep the library loaded until after nvmlShutdown.
            let init = std::mem::transmute::<unsafe extern "system" fn() -> isize, Status>(
                GetProcAddress(h, c"nvmlInit_v2".as_ptr().cast())?,
            );
            let stop = std::mem::transmute::<unsafe extern "system" fn() -> isize, Status>(
                GetProcAddress(h, c"nvmlShutdown".as_ptr().cast())?,
            );
            let get = std::mem::transmute::<unsafe extern "system" fn() -> isize, Handle>(
                GetProcAddress(h, c"nvmlDeviceGetHandleByIndex_v2".as_ptr().cast())?,
            );
            if init() != 0 {
                return None;
            }
            let mut m = Self {
                _lib: lib,
                stop,
                device: null_mut(),
                temp: std::mem::transmute::<FARPROC, Option<Temp>>(GetProcAddress(
                    h,
                    c"nvmlDeviceGetTemperature".as_ptr().cast(),
                )),
                fan: std::mem::transmute::<FARPROC, Option<Fan>>(GetProcAddress(
                    h,
                    c"nvmlDeviceGetFanSpeed".as_ptr().cast(),
                )),
            };
            if get(0, &mut m.device) != 0 {
                return None;
            }
            Some(m)
        }
    }
    pub fn read(&self) -> String {
        let mut t = 0;
        let mut f = 0;
        let temp = if self
            .temp
            .is_some_and(|get| unsafe { get(self.device, 0, &mut t) == 0 })
        {
            format!("{t} °C")
        } else {
            "unavailable".into()
        };
        let fan = if self
            .fan
            .is_some_and(|get| unsafe { get(self.device, &mut f) == 0 })
        {
            format!("{f}%")
        } else {
            "unavailable".into()
        };
        format!("NVIDIA GPU 0   ·   {temp}   ·   Fan target {fan}")
    }
}
#[test]
fn optional_sensors() {
    if let Some(m) = Monitor::open() {
        let s = m.read();
        println!("{s}");
        assert!(s.contains("Fan target"));
    }
}
