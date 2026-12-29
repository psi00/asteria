use std::ffi::c_void;
use std::path::Path;
use std::time::{Duration, Instant};

type Handle = *mut c_void;

const PROCESS_CREATE_THREAD: u32 = 0x0002;
const PROCESS_VM_OPERATION: u32 = 0x0008;
const PROCESS_VM_READ: u32 = 0x0010;
const PROCESS_VM_WRITE: u32 = 0x0020;
const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
const SYNCHRONIZE: u32 = 0x0010_0000;
const MEM_COMMIT_RESERVE: u32 = 0x3000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_READWRITE: u32 = 0x04;
const WAIT_TIMEOUT: u32 = 258;
const TH32CS_SNAPMODULE: u32 = 0x18;
const NULL: Handle = std::ptr::null_mut();
const INVALID_HANDLE: Handle = usize::MAX as Handle;

#[repr(C)]
struct ModuleEntry32W {
    dw_size: u32,
    th32_module_id: u32,
    th32_process_id: u32,
    glblcnt_usage: u32,
    proccnt_usage: u32,
    mod_base_addr: *mut u8,
    mod_base_size: u32,
    h_module: *mut c_void,
    sz_module: [u16; 256],
    sz_exe_path: [u16; 260],
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn VirtualAllocEx(h: Handle, addr: *mut c_void, size: usize, alloc: u32, protect: u32) -> *mut c_void;
    fn VirtualFreeEx(h: Handle, addr: *mut c_void, size: usize, free: u32) -> i32;
    fn WriteProcessMemory(h: Handle, base: *mut c_void, buf: *const c_void, size: usize, written: *mut usize) -> i32;
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetProcAddress(h: Handle, name: *const u8) -> *mut c_void;
    fn GetModuleHandleExW(flags: u32, name: *const u16, out: *mut Handle) -> i32;
    fn GetModuleFileNameW(h: Handle, buf: *mut u16, size: u32) -> u32;
    fn CreateRemoteThread(h: Handle, attrs: *mut c_void, stack: usize, start: *mut c_void, param: *mut c_void, flags: u32, tid: *mut u32) -> Handle;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn GetExitCodeThread(h: Handle, code: *mut u32) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn GetLastError() -> u32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Module32FirstW(snap: Handle, entry: *mut ModuleEntry32W) -> i32;
    fn Module32NextW(snap: Handle, entry: *mut ModuleEntry32W) -> i32;
    fn EnumWindows(cb: extern "system" fn(Handle, usize) -> i32, lparam: usize) -> i32;
    fn ShowWindow(h: Handle, cmd: i32) -> i32;
    fn SetWindowPos(h: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetClassNameW(h: Handle, buf: *mut u16, n: i32) -> i32;
    fn GetWindowThreadProcessId(h: Handle, pid: *mut u32) -> u32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_buf(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn modules(pid: u32) -> Vec<(String, String, u64)> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
        if snap.is_null() || snap == INVALID_HANDLE {
            return out;
        }
        let mut me: ModuleEntry32W = std::mem::zeroed();
        me.dw_size = std::mem::size_of::<ModuleEntry32W>() as u32;
        let mut ok = Module32FirstW(snap, &mut me) != 0;
        while ok {
            out.push((
                wide_buf(&me.sz_module),
                wide_buf(&me.sz_exe_path),
                me.mod_base_addr as u64,
            ));
            ok = Module32NextW(snap, &mut me) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// Resume every thread of a process created suspended (NtResumeProcess).
pub fn resume_process(pid: u32) -> bool {
    type NtResumeProcessFn = unsafe extern "system" fn(Handle) -> i32;
    unsafe {
        let ntdll = GetModuleHandleW(wide("ntdll.dll").as_ptr());
        if ntdll.is_null() {
            return false;
        }
        let addr = GetProcAddress(ntdll, b"NtResumeProcess\0".as_ptr());
        if addr.is_null() {
            return false;
        }
        let f: NtResumeProcessFn = std::mem::transmute(addr);
        // PROCESS_SUSPEND_RESUME (0x800) | SYNCHRONIZE
        let h = OpenProcess(0x800 | SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return false;
        }
        let status = f(h);
        CloseHandle(h);
        status == 0
    }
}

/// Hide every top-level window owned by `pid` (headless host splash window).
pub fn hide_pid_windows(pid: u32) {
    extern "system" fn cb(hwnd: Handle, lparam: usize) -> i32 {
        unsafe {
            let mut wpid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut wpid);
            if wpid as usize == lparam {
                ShowWindow(hwnd, 0);
                SetWindowPos(hwnd, std::ptr::null_mut(), -32000, -32000, 0, 0, 0x15);
            }
        }
        1
    }
    unsafe {
        EnumWindows(cb, pid as usize);
    }
}

/// Hide console windows owned by `pid` (injected DLLs may call AllocConsole).
pub fn hide_pid_console(pid: u32) {
    extern "system" fn cb(hwnd: Handle, lparam: usize) -> i32 {
        unsafe {
            let mut wpid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut wpid);
            if wpid as usize != lparam {
                return 1;
            }
            let mut buf = [0u16; 64];
            let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if n > 0 && wide_buf(&buf[..n as usize]) == "ConsoleWindowClass" {
                ShowWindow(hwnd, 0);
                SetWindowPos(hwnd, std::ptr::null_mut(), -32000, -32000, 0, 0, 0x15);
            }
        }
        1
    }
    unsafe {
        EnumWindows(cb, pid as usize);
    }
}

/// Poll-hide a pid's windows: 10ms for the first 2s, then 100ms, then 500ms for ~2 minutes.
pub fn hide_windows_thread(pid: u32, console_only: bool) {
    std::thread::spawn(move || {
        for i in 0..520 {
            if console_only {
                hide_pid_console(pid);
            } else {
                hide_pid_windows(pid);
            }
            if !process_alive(pid) {
                break;
            }
            let delay = if i < 200 {
                10
            } else if i < 280 {
                100
            } else {
                500
            };
            std::thread::sleep(Duration::from_millis(delay));
        }
    });
}

pub fn process_alive(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(SYNCHRONIZE | PROCESS_QUERY_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let r = WaitForSingleObject(h, 0);
        CloseHandle(h);
        r == WAIT_TIMEOUT
    }
}

/// Inject a DLL with CreateRemoteThread(LoadLibraryW), resolving the remote LoadLibraryW
/// from the target's own kernel32 base so ASLR does not break the call.
pub fn inject(pid: u32, dll: &Path, timeout: Duration, progress: &dyn Fn(String)) -> Result<(), String> {
    let dll_path = resolve(dll)?;
    let (_, local_name, offset) = unsafe { local_loadlib()? };

    let start = Instant::now();
    let remote_base = loop {
        if !process_alive(pid) {
            return Err("process exited before injection".into());
        }
        if let Some((_, _, base)) = modules(pid)
            .into_iter()
            .find(|(name, _, _)| name.eq_ignore_ascii_case(&local_name))
        {
            break base;
        }
        if start.elapsed() > Duration::from_secs(10) {
            return Err(format!("process never initialized its loader ({local_name})"));
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let remote_load = remote_base.wrapping_add(offset) as *mut c_void;
    inject_at(pid, dll, &dll_path, remote_load, timeout, progress)
}

/// Inject into a process created suspended (its loader list is empty; system DLLs share one ASLR
/// base per boot, so our own LoadLibraryW address is valid in the target).
pub fn inject_suspended(pid: u32, dll: &Path, timeout: Duration, progress: &dyn Fn(String)) -> Result<(), String> {
    let dll_path = resolve(dll)?;
    let (loadlib, _, _) = unsafe { local_loadlib()? };
    inject_at(pid, dll, &dll_path, loadlib, timeout, progress)
}

fn resolve(dll: &Path) -> Result<String, String> {
    std::fs::canonicalize(dll)
        .map_err(|e| format!("cannot resolve {}: {e}", dll.display()))
        .map(|p| p.to_string_lossy().into_owned())
}

unsafe fn local_loadlib() -> Result<(*mut c_void, String, u64), String> {
    let loadlib = {
        let k32 = GetModuleHandleW(wide("kernel32.dll").as_ptr());
        if k32.is_null() {
            return Err("GetModuleHandleW(kernel32) failed".into());
        }
        GetProcAddress(k32, b"LoadLibraryW\0".as_ptr())
    };
    if loadlib.is_null() {
        return Err("GetProcAddress(LoadLibraryW) failed".into());
    }
    let mut local_mod: Handle = NULL;
    if GetModuleHandleExW(0x6, loadlib as *const u16, &mut local_mod) == 0 || local_mod.is_null() {
        return Err(format!("GetModuleHandleExW failed ({})", GetLastError()));
    }
    let mut fbuf = [0u16; 1024];
    let n = GetModuleFileNameW(local_mod, fbuf.as_mut_ptr(), fbuf.len() as u32);
    let local_path = wide_buf(&fbuf[..n as usize]);
    let local_name = Path::new(&local_path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let offset = (loadlib as u64).wrapping_sub(local_mod as u64);
    Ok((loadlib, local_name, offset))
}

fn inject_at(
    pid: u32,
    dll: &Path,
    dll_path: &str,
    remote_load: *mut c_void,
    timeout: Duration,
    progress: &dyn Fn(String),
) -> Result<(), String> {
    unsafe {
        let access = PROCESS_CREATE_THREAD
            | PROCESS_QUERY_INFORMATION
            | PROCESS_VM_OPERATION
            | PROCESS_VM_WRITE
            | PROCESS_VM_READ
            | SYNCHRONIZE;
        let h = OpenProcess(access, 0, pid);
        if h.is_null() {
            return Err(format!("OpenProcess failed ({})", GetLastError()));
        }

        let result = (|| -> Result<(), String> {
            let bytes: Vec<u16> = dll_path.encode_utf16().chain(std::iter::once(0)).collect();
            let byte_len = bytes.len() * 2;
            let mem = VirtualAllocEx(h, NULL, byte_len, MEM_COMMIT_RESERVE, PAGE_READWRITE);
            if mem.is_null() {
                return Err(format!("VirtualAllocEx failed ({})", GetLastError()));
            }
            let mut written = 0usize;
            if WriteProcessMemory(h, mem, bytes.as_ptr() as *const c_void, byte_len, &mut written) == 0
                || written != byte_len
            {
                let e = GetLastError();
                VirtualFreeEx(h, mem, 0, MEM_RELEASE);
                return Err(format!("WriteProcessMemory failed ({e})"));
            }
            let mut tid = 0u32;
            let thread = CreateRemoteThread(h, NULL, 0, remote_load, mem, 0, &mut tid);
            if thread.is_null() {
                let e = GetLastError();
                VirtualFreeEx(h, mem, 0, MEM_RELEASE);
                return Err(format!("CreateRemoteThread failed ({e})"));
            }
            let mut out = Ok(());
            let started = Instant::now();
            let mut reported = u64::MAX;
            loop {
                let r = WaitForSingleObject(thread, 0);
                if r == 0 {
                    let mut code = 0u32;
                    if GetExitCodeThread(thread, &mut code) == 0 {
                        out = Err(format!("GetExitCodeThread failed ({})", GetLastError()));
                    } else {
                        if code == 0 {
                            out = Err("LoadLibraryW returned 0".into());
                        }
                        let name = dll
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        progress(format!(
                            "Loaded {} ({:.1}s, loader=0x{code:08X})",
                            name,
                            started.elapsed().as_secs_f64()
                        ));
                    }
                    break;
                } else if r != WAIT_TIMEOUT {
                    out = Err(format!("WaitForSingleObject failed ({r})"));
                    break;
                }
                if !process_alive(pid) {
                    out = Err("process exited while loading DLL".into());
                    break;
                }
                if started.elapsed() > timeout {
                    out = Err(format!("timed out loading {}", dll.display()));
                    break;
                }
                let secs = started.elapsed().as_secs();
                if secs / 5 != reported {
                    reported = secs / 5;
                    let name = dll
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    progress(format!("Loading {name}... {secs}s"));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            CloseHandle(thread);
            VirtualFreeEx(h, mem, 0, MEM_RELEASE);
            out
        })();
        CloseHandle(h);
        result
    }
}
