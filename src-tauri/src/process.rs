//! Start suspended, attach to an owned Job Object, then resume with a hidden console.
use std::{fs::File, io, os::windows::io::AsRawHandle, path::Path};
use windows_sys::Win32::{Foundation::*, Security::SECURITY_ATTRIBUTES, System::Threading::*};
// A short-lived copy sends Ctrl+C. The UI never attaches to a console.
pub fn run_signal_helper() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--internal-signal") {
        return false;
    }
    let Some(pid) = args.next().and_then(|p| p.parse::<u32>().ok()) else {
        return true;
    };
    unsafe {
        use windows_sys::Win32::System::Console::*;
        if AttachConsole(pid) != 0 {
            SetConsoleCtrlHandler(None, 1);
            GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0);
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
    true
}
pub fn send_interrupt(pid: u32) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let mut exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if exe
        .parent()
        .and_then(|p| p.file_name())
        .is_some_and(|s| s == "deps")
    {
        exe = exe
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("prismml-tray.exe");
    }
    let mut helper = std::process::Command::new(exe)
        .args(["--internal-signal", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        if helper.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Ok(());
        }
        if std::time::Instant::now() > limit {
            let _ = helper.kill();
            let _ = helper.wait();
            return Err("退出信号助手超时".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
pub struct Process {
    pub handle: HANDLE,
    pid: u32,
}
unsafe impl Send for Process {}
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}
impl Process {
    pub fn id(&self) -> u32 {
        self.pid
    }
    pub fn try_wait(&mut self) -> io::Result<Option<u32>> {
        unsafe {
            match WaitForSingleObject(self.handle, 0) {
                WAIT_OBJECT_0 => {
                    let mut code = 0;
                    if GetExitCodeProcess(self.handle, &mut code) == 0 {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(Some(code))
                }
                WAIT_TIMEOUT => Ok(None),
                _ => Err(io::Error::last_os_error()),
            }
        }
    }
    pub fn kill(&mut self) -> io::Result<()> {
        if unsafe { TerminateProcess(self.handle, 1) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    pub fn wait(&mut self) -> io::Result<u32> {
        unsafe {
            if WaitForSingleObject(self.handle, 10000) != WAIT_OBJECT_0 {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "等待进程退出超时"));
            }
            let mut code = 0;
            GetExitCodeProcess(self.handle, &mut code);
            Ok(code)
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in s.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        if c == '"' {
            out.push_str(&"\\".repeat(slashes * 2 + 1));
            out.push('"')
        } else {
            out.push_str(&"\\".repeat(slashes));
            out.push(c)
        }
        slashes = 0;
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}
pub fn spawn(
    exe: &str,
    cwd: &str,
    args: &[String],
    out: &File,
    err: &File,
    job: &super::Job,
) -> Result<Process, String> {
    unsafe {
        let mut attr = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: 1,
        };
        let current = GetCurrentProcess();
        let mut stdout = std::ptr::null_mut();
        let mut stderr = std::ptr::null_mut();
        if DuplicateHandle(
            current,
            out.as_raw_handle() as HANDLE,
            current,
            &mut stdout,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        ) == 0
        {
            return Err(io::Error::last_os_error().to_string());
        }
        if DuplicateHandle(
            current,
            err.as_raw_handle() as HANDLE,
            current,
            &mut stderr,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        ) == 0
        {
            CloseHandle(stdout);
            return Err(io::Error::last_os_error().to_string());
        }
        let nul = windows_sys::Win32::Storage::FileSystem::CreateFileW(
            wide("NUL").as_ptr(),
            0x80000000,
            3,
            &mut attr,
            3,
            0,
            std::ptr::null_mut(),
        );
        let mut startup: STARTUPINFOW = std::mem::zeroed();
        startup.cb = std::mem::size_of_val(&startup) as u32;
        startup.dwFlags = STARTF_USESHOWWINDOW | STARTF_USESTDHANDLES;
        startup.wShowWindow = 0;
        startup.hStdOutput = stdout;
        startup.hStdError = stderr;
        startup.hStdInput = nul;
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        let mut cmd = wide(
            &std::iter::once(exe.to_string())
                .chain(args.iter().cloned())
                .map(|s| quote(&s))
                .collect::<Vec<_>>()
                .join(" "),
        );
        let ok = CreateProcessW(
            wide(exe).as_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP | CREATE_SUSPENDED,
            std::ptr::null(),
            wide(Path::new(cwd).to_str().unwrap()).as_ptr(),
            &startup,
            &mut info,
        );
        let error = io::Error::last_os_error();
        CloseHandle(stdout);
        CloseHandle(stderr);
        if nul != INVALID_HANDLE_VALUE {
            CloseHandle(nul);
        }
        if ok == 0 {
            return Err(format!("无法启动引擎，请检查 DLL 依赖：{error}"));
        }
        let mut process = Process {
            handle: info.hProcess,
            pid: info.dwProcessId,
        };
        if let Err(e) = job.assign(&process) {
            let _ = process.kill();
            let _ = process.wait();
            CloseHandle(info.hThread);
            return Err(e);
        }
        if ResumeThread(info.hThread) == u32::MAX {
            let _ = process.kill();
            CloseHandle(info.hThread);
            return Err("无法恢复推理进程".into());
        }
        CloseHandle(info.hThread);
        Ok(process)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_argument_escaping() {
        assert_eq!(quote("simple"), "\"simple\"");
        assert_eq!(quote("a b"), "\"a b\"");
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote("D:\\path\\"), "\"D:\\path\\\\\"");
    }
}
