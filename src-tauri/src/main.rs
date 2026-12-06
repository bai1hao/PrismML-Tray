#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    net::{SocketAddr, TcpListener},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::*,
};
mod parameters;
mod process;
mod settings;
use process::Process as Child;
const NO_WINDOW: u32 = 0x08000000;
#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Config {
    executable: String,
    working_directory: String,
    model: String,
    mmproj: String,
    args: Vec<String>,
    port: u16,
    #[serde(default = "enabled")]
    auto_port: bool,
    load_timeout_seconds: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self{executable:r"engine\llama-server.exe".into(),working_directory:r"engine".into(),model:r"D:\AI\Models\local\Ternary-Bonsai-2.5-27B-GGUF\Ternary-Bonsai-2.5-27B-PTQ1_0-mtp.gguf".into(),mmproj:r"D:\AI\Models\local\Ternary-Bonsai-2.5-27B-GGUF\Ternary-Bonsai-2.5-27B-mmproj-BF16.gguf".into(),args:["-ngl","99","-fa","on","-c","32768","-np","1","--temp","1.0","--top-p","0.95","--top-k","20","--min-p","0","--jinja","--spec-type","draft-mtp","--spec-draft-n-max","3","--spec-draft-p-min","0.1"].iter().map(|s|s.to_string()).collect(),port:8080,auto_port:true,load_timeout_seconds:600}
    }
}
fn enabled() -> bool {
    true
}
fn available_port(start: u16, automatic: bool) -> Result<u16, String> {
    if start == 0 {
        return Err("端口必须为 1–65535".into());
    }
    for port in start..=if automatic {
        start.saturating_add(99)
    } else {
        start
    } {
        match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))) {
            Ok(listener) => {
                drop(listener);
                return Ok(port);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {}
            Err(error) => return Err(format!("无法使用端口 {port}：{error}")),
        }
    }
    Err(if automatic {
        format!("从 {start} 开始的 100 个候选端口均不可用")
    } else {
        format!("端口 {start} 已被占用，请修改端口或启用自动寻找")
    })
}
struct Job(HANDLE);
fn application_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("无法定位软件目录")?;
    #[cfg(test)]
    if dir.file_name().is_some_and(|n| n == "deps") {
        return Ok(dir.parent().ok_or("无法定位测试软件目录")?.to_path_buf());
    }
    Ok(dir.to_path_buf())
}
impl Config {
    fn migrate_engine(&mut self) -> bool {
        if self
            .executable
            .eq_ignore_ascii_case(r"D:\AI\llama-prism\llama-server.exe")
            && self
                .working_directory
                .eq_ignore_ascii_case(r"D:\AI\llama-prism")
        {
            self.executable = r"engine\llama-server.exe".into();
            self.working_directory = "engine".into();
            return true;
        }
        false
    }
    fn resolve_engine(mut self, base: &std::path::Path) -> Self {
        self.migrate_engine();
        if PathBuf::from(&self.executable).is_relative() {
            self.executable = base.join(&self.executable).to_string_lossy().into_owned();
        }
        if PathBuf::from(&self.working_directory).is_relative() {
            self.working_directory = base
                .join(&self.working_directory)
                .to_string_lossy()
                .into_owned();
        }
        self
    }
}
unsafe impl Send for Job {}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Job {
    fn new() -> Result<Self, String> {
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return Err("无法创建进程隔离任务".into());
            }
            let job = Self(h);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as _,
                std::mem::size_of_val(&info) as u32,
            ) == 0
            {
                return Err("无法配置进程退出保护".into());
            }
            Ok(job)
        }
    }
    fn assign(&self, child: &Child) -> Result<(), String> {
        if unsafe { AssignProcessToJobObject(self.0, child.handle) } == 0 {
            Err("无法隔离推理进程，已取消启动".into())
        } else {
            Ok(())
        }
    }
    fn terminate(&self) {
        unsafe {
            TerminateJobObject(self.0, 1);
        }
    }
    fn empty(&self) -> bool {
        unsafe {
            let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            QueryInformationJobObject(
                self.0,
                JobObjectBasicAccountingInformation,
                &mut info as *mut _ as _,
                std::mem::size_of_val(&info) as u32,
                std::ptr::null_mut(),
            ) != 0
                && info.ActiveProcesses == 0
        }
    }
}
#[derive(Serialize, Clone)]
struct Gpu {
    name: String,
    used: f64,
    total: f64,
}
#[derive(Serialize, Clone)]
struct Snapshot {
    status: String,
    error: Option<String>,
    gpu: Vec<Gpu>,
    pid: Option<u32>,
    api_base: String,
    model_name: String,
    pending_restart: bool,
}
struct Inner {
    launch_requested_port: Option<u16>,
    running_config: Option<Config>,
    child: Option<Child>,
    job: Option<Job>,
    status: String,
    error: Option<String>,
    since: Instant,
    generation: u64,
    gpu: Vec<Gpu>,
}
struct Service {
    inner: Mutex<Inner>,
    operation: Mutex<()>,
    dir: PathBuf,
    client: reqwest::blocking::Client,
}
impl Service {
    fn log(&self, msg: &str) {
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("app.log"))
        {
            let _ = writeln!(f, "{:?} {msg}", std::time::SystemTime::now());
        }
    }
    fn config(&self) -> Result<Config, String> {
        let config: Config = serde_json::from_slice(
            &fs::read(self.dir.join("config.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("配置文件格式错误：{e}"))?;
        Ok(config.resolve_engine(&application_dir()?))
    }
    fn snapshot(&self) -> Snapshot {
        let configured = self.config().ok();
        let i = self.inner.lock().unwrap();
        let effective = i.running_config.as_ref().or(configured.as_ref());
        Snapshot {
            status: i.status.clone(),
            error: i.error.clone(),
            gpu: i.gpu.clone(),
            pid: i.child.as_ref().map(Child::id),
            api_base: format!(
                "http://127.0.0.1:{}",
                effective.map(|c| c.port).unwrap_or(8080)
            ),
            model_name: effective
                .and_then(|c| std::path::Path::new(&c.model).file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            pending_restart: i
                .running_config
                .as_ref()
                .zip(configured.as_ref())
                .is_some_and(|(a, b)| {
                    let mut requested = b.clone();
                    if b.auto_port && b.port == i.launch_requested_port.unwrap_or(a.port) {
                        requested.port = a.port;
                    }
                    a != &requested
                }),
        }
    }
    fn start(&self) -> Result<(), String> {
        let _op = self.operation.lock().unwrap();
        self.start_locked()
    }
    fn start_locked(&self) -> Result<(), String> {
        if self.inner.lock().unwrap().child.is_some() {
            return Err("服务已启动，请勿重复启动".into());
        }
        let result = (|| {
            let mut c = self.config()?;
            for (label, path) in [
                ("推理引擎", &c.executable),
                ("语言模型", &c.model),
                ("视觉模块", &c.mmproj),
            ] {
                if !PathBuf::from(path).is_file() {
                    return Err(format!("{label}文件不存在：{path}"));
                }
            }
            if !PathBuf::from(&c.working_directory).is_dir() {
                return Err("工作目录不存在".into());
            }
            if c.args.iter().any(|x| {
                ["--host", "--port", "-m", "--model", "--mmproj"]
                    .iter()
                    .any(|k| x == k || x.starts_with(&format!("{k}=")))
            }) {
                return Err("请通过配置的路径和 port 字段设置模型与端口".into());
            }
            let requested = c.port;
            c.port = available_port(c.port, c.auto_port)?;
            if c.port != requested {
                self.log(&format!("port {requested} occupied; selected {}", c.port));
            }
            let log = self.dir.join("server.log");
            if fs::metadata(&log)
                .map(|m| m.len() > 10 * 1024 * 1024)
                .unwrap_or(false)
            {
                let _ = fs::rename(&log, self.dir.join("server.previous.log"));
            }
            let output = OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
                .map_err(|e| e.to_string())?;
            let err = output.try_clone().map_err(|e| e.to_string())?;
            let job = Job::new()?;
            let mut args = vec![
                "-m".into(),
                c.model.clone(),
                "--mmproj".into(),
                c.mmproj.clone(),
            ];
            args.extend(c.args.clone());
            args.extend([
                "--host".into(),
                "127.0.0.1".into(),
                "--port".into(),
                c.port.to_string(),
            ]);
            let child = process::spawn(
                &c.executable,
                &c.working_directory,
                &args,
                &output,
                &err,
                &job,
            )?;
            let mut i = self.inner.lock().unwrap();
            i.child = Some(child);
            i.running_config = Some(c.clone());
            i.launch_requested_port = Some(requested);
            i.job = Some(job);
            i.status = "loading".into();
            i.error = None;
            i.since = Instant::now();
            i.generation += 1;
            self.log("service started");
            Ok(())
        })();
        if let Err(e) = &result {
            let mut i = self.inner.lock().unwrap();
            i.status = "failed".into();
            i.error = Some(e.clone());
            self.log(e)
        }
        result
    }
    fn stop(&self) -> Result<(), String> {
        let _op = self.operation.lock().unwrap();
        self.stop_locked()
    }
    fn stop_locked(&self) -> Result<(), String> {
        let (mut child, job) = {
            let mut i = self.inner.lock().unwrap();
            if i.child.is_none() {
                i.status = "stopped".into();
                i.error = None;
                return Ok(());
            }
            i.status = "stopping".into();
            i.generation += 1;
            (i.child.take().unwrap(), i.job.take().unwrap())
        };
        if let Err(e) = process::send_interrupt(child.id()) {
            self.log(&e);
        }
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            if child.try_wait().ok().flatten().is_some() && job.empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !job.empty() {
            job.terminate();
        }
        let _ = child.wait();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !job.empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut i = self.inner.lock().unwrap();
        if !job.empty() {
            i.child = Some(child);
            i.job = Some(job);
            i.status = "failed".into();
            i.error = Some("进程树尚未完全退出，禁止重启".into());
            return Err(i.error.clone().unwrap());
        }
        i.status = "stopped".into();
        i.running_config = None;
        i.error = None;
        self.log("service stopped; process tree empty");
        Ok(())
    }
    fn restart(&self) -> Result<(), String> {
        let _op = self.operation.lock().unwrap();
        self.stop_locked()?;
        self.start_locked()
    }
    fn poll(&self) {
        let gpu = read_gpu();
        let config = self.inner.lock().unwrap().running_config.clone();
        let (generation, active) = {
            let mut i = self.inner.lock().unwrap();
            i.gpu = gpu;
            let exited = i.child.as_mut().and_then(|c| c.try_wait().ok().flatten());
            if let Some(code) = exited {
                if let Some(job) = i.job.take() {
                    job.terminate()
                }
                i.child = None;
                i.running_config = None;
                i.status = "failed".into();
                i.error = Some(format!(
                    "推理进程已退出（{code}），请检查 server.log 与 DLL 依赖"
                ));
            }
            (i.generation, i.child.is_some())
        };
        if !active {
            return;
        }
        // Let the engine bind before probing; a premature failed connect can
        // consume the selected port from Windows' dynamic client-port range.
        if self.inner.lock().unwrap().since.elapsed() < Duration::from_secs(1) {
            return;
        }
        let Some(c) = config else { return };
        let healthy = self
            .client
            .get(format!("http://127.0.0.1:{}/health", c.port))
            .send()
            .map(|r| r.status().is_success())
            .unwrap_or(false);
        let mut i = self.inner.lock().unwrap();
        if generation != i.generation || i.child.is_none() {
            return;
        }
        if healthy {
            i.status = "running".into();
            i.error = None
        } else if i.since.elapsed() > Duration::from_secs(c.load_timeout_seconds)
            && i.status == "loading"
        {
            drop(i);
            let _op = self.operation.lock().unwrap();
            if self.inner.lock().unwrap().generation != generation {
                return;
            }
            let _ = self.stop_locked();
            let mut i = self.inner.lock().unwrap();
            i.status = "failed".into();
            i.error = Some("模型加载超时，请检查 server.log".into());
        } else if i.status == "running" {
            i.status = "loading".into();
            i.since = Instant::now();
        }
    }
}
fn read_gpu() -> Vec<Gpu> {
    let exe = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32/nvidia-smi.exe");
    let Ok(out) = Command::new(exe)
        .args([
            "--query-gpu=name,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(NO_WINDOW)
        .output()
    else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let p: Vec<_> = line.split(',').map(str::trim).collect();
            if p.len() != 3 {
                return None;
            }
            let used = p[1].parse().ok()?;
            let total = p[2].parse::<f64>().ok()?;
            if total <= 0.0 {
                return None;
            }
            Some(Gpu {
                name: p[0].into(),
                used,
                total,
            })
        })
        .collect()
}
#[tauri::command]
fn snapshot(s: tauri::State<Arc<Service>>) -> Snapshot {
    s.snapshot()
}
#[tauri::command]
async fn start_service(s: tauri::State<'_, Arc<Service>>) -> Result<(), String> {
    let s = s.inner().clone();
    tauri::async_runtime::spawn_blocking(move || s.start())
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn stop_service(s: tauri::State<'_, Arc<Service>>) -> Result<(), String> {
    let s = s.inner().clone();
    tauri::async_runtime::spawn_blocking(move || s.stop())
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn restart_service(s: tauri::State<'_, Arc<Service>>) -> Result<(), String> {
    let s = s.inner().clone();
    tauri::async_runtime::spawn_blocking(move || s.restart())
        .await
        .map_err(|e| e.to_string())?
}
fn icon(status: &str) -> Image<'static> {
    let color = match status {
        "running" => [71, 151, 113, 255],
        "failed" => [202, 85, 85, 255],
        "loading" | "stopping" => [191, 153, 79, 255],
        _ => [125, 137, 151, 255],
    };
    let mut rgba = vec![0; 32 * 32 * 4];
    for y in 0..32i32 {
        for x in 0..32i32 {
            let dx = (x - 16).abs();
            let dy = (y - 16).abs();
            if dx + dy / 2 < 13 && dy < 13 {
                let n = ((y * 32 + x) * 4) as usize;
                rgba[n..n + 4].copy_from_slice(&color)
            }
        }
    }
    Image::new_owned(rgba, 32, 32)
}
struct PopupAnchor(Mutex<Option<tauri::PhysicalPosition<f64>>>);
fn show(app: &tauri::AppHandle) {
    show_at(app, None);
}
fn show_at(app: &tauri::AppHandle, point: Option<tauri::PhysicalPosition<f64>>) {
    if let Some(w) = app.get_webview_window("main") {
        let anchor = app.state::<PopupAnchor>();
        let mut saved = anchor.0.lock().unwrap();
        if point.is_some() {
            *saved = point;
        }
        let monitor = saved
            .and_then(|p| w.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| w.primary_monitor().ok().flatten());
        if let Some(monitor) = monitor {
            let scale = monitor.scale_factor();
            let area = monitor.work_area();
            let width = (380.0 * scale).round() as i32;
            let height = (440.0 * scale).round() as i32;
            let gap = (10.0 * scale).round() as i32;
            let right = area.position.x + area.size.width as i32;
            let bottom = area.position.y + area.size.height as i32;
            let (x, y) = saved
                .map(|p| (p.x as i32 - width + 24, p.y as i32 - height - gap))
                .unwrap_or((right - width - gap, bottom - height - gap));
            let x = x.clamp(
                area.position.x + gap,
                (right - width - gap).max(area.position.x + gap),
            );
            let y = y.clamp(
                area.position.y + gap,
                (bottom - height - gap).max(area.position.y + gap),
            );
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
        drop(saved);
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_port_skips_occupied_without_taking_it() {
        let busy = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = busy.local_addr().unwrap().port();
        assert!(available_port(port, false).is_err());
        let next = available_port(port, true).unwrap();
        assert!(next > port && next <= port.saturating_add(99));
        assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
        assert!(available_port(0, true).is_err());
    }
    #[test]
    fn bundled_engine_paths_follow_application_directory() {
        let config = Config::default();
        let resolved = config
            .clone()
            .resolve_engine(std::path::Path::new(r"D:\moved software"));
        assert_eq!(
            resolved.executable,
            r"D:\moved software\engine\llama-server.exe"
        );
        assert_eq!(resolved.working_directory, r"D:\moved software\engine");
        assert_eq!(resolved.model, config.model);
        assert_eq!(resolved.mmproj, config.mmproj);
        assert_eq!(resolved.args, config.args);
        assert_eq!(resolved.port, config.port);
    }
    #[test]
    fn migration_preserves_model_and_arguments() {
        let original = Config::default();
        let mut config = original.clone();
        config.executable = r"D:\AI\llama-prism\llama-server.exe".into();
        config.working_directory = r"D:\AI\llama-prism".into();
        assert!(config.migrate_engine());
        assert!(!config.migrate_engine());
        assert_eq!(config.model, original.model);
        assert_eq!(config.args, original.args);
        assert_eq!(config.mmproj, original.mmproj);
        config.executable = r"D:\custom\llama-server.exe".into();
        assert!(!config.migrate_engine());
    }
    pub(super) fn fixture(config: &Config) -> Arc<Service> {
        let dir = std::env::temp_dir().join(format!(
            "prismml-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.json"), serde_json::to_vec(config).unwrap()).unwrap();
        Arc::new(Service {
            inner: Mutex::new(Inner {
                child: None,
                job: None,
                status: "stopped".into(),
                error: None,
                since: Instant::now(),
                generation: 0,
                gpu: vec![],
                running_config: None,
                launch_requested_port: None,
            }),
            operation: Mutex::new(()),
            dir,
            client: reqwest::blocking::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(1))
                .build()
                .unwrap(),
        })
    }
    #[test]
    fn missing_model_is_clear() {
        let mut c = Config::default();
        c.model = r"D:\missing-prismml-test.gguf".into();
        let s = fixture(&c);
        assert!(s.start().unwrap_err().contains("语言模型文件不存在"));
        assert_eq!(s.snapshot().status, "failed");
        assert!(s.snapshot().pid.is_none());
    }
    #[test]
    fn occupied_port_is_not_terminated() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = Config::default();
        c.port = port.local_addr().unwrap().port();
        c.auto_port = false;
        let s = fixture(&c);
        assert!(s.start().unwrap_err().contains("已被占用"));
        s.stop().unwrap();
        assert!(std::net::TcpStream::connect(port.local_addr().unwrap()).is_ok());
    }
    #[test]
    fn concurrent_stops_are_safe() {
        let s = fixture(&Config::default());
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let s = s.clone();
                std::thread::spawn(move || s.stop().unwrap())
            })
            .collect();
        for t in threads {
            t.join().unwrap()
        }
        assert_eq!(s.snapshot().status, "stopped");
    }
    #[test]
    fn job_cleans_descendants_and_preserves_unrelated_process() {
        let mut unrelated = TestChild(
            Command::new(r"C:\Windows\System32\ping.exe")
                .args(["-t", "127.0.0.1"])
                .creation_flags(NO_WINDOW)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap(),
        );
        let job = Job::new().unwrap();
        let log = FileForTest::new();
        let mut child = process::spawn(
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            r"C:\Windows\System32",
            &[
                "-NoProfile".into(),
                "-Command".into(),
                "& ping.exe -t 127.0.0.1".into(),
            ],
            &log.0,
            &log.0,
            &job,
        )
        .unwrap();
        std::thread::sleep(Duration::from_secs(3));
        unsafe {
            let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            assert_ne!(
                QueryInformationJobObject(
                    job.0,
                    JobObjectBasicAccountingInformation,
                    &mut info as *mut _ as _,
                    std::mem::size_of_val(&info) as u32,
                    std::ptr::null_mut()
                ),
                0
            );
            assert!(
                info.ActiveProcesses >= 2,
                "shell and descendant must both belong to job"
            );
        }
        drop(job);
        child.wait().unwrap();
        assert!(unrelated.0.try_wait().unwrap().is_none());
    }
    struct FileForTest(std::fs::File);
    struct TestChild(std::process::Child);
    impl Drop for TestChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    impl FileForTest {
        fn new() -> Self {
            Self(OpenOptions::new().write(true).open("NUL").unwrap())
        }
    }
    struct Cleanup(Arc<Service>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = self.0.stop();
        }
    }
    pub(super) fn ready(s: &Service) {
        let limit = Instant::now() + Duration::from_secs(600);
        loop {
            s.poll();
            let d = s.snapshot();
            if d.status == "running" {
                return;
            }
            assert_ne!(d.status, "failed", "{:?}", d.error);
            assert!(Instant::now() < limit, "model load timeout");
            std::thread::sleep(Duration::from_secs(2));
        }
    }
    #[test]
    #[ignore = "loads the user's real GPU model; run explicitly"]
    fn real_prismml_lifecycle() {
        let s = fixture(&Config::default());
        let _cleanup = Cleanup(s.clone());
        let before = read_gpu();
        s.start().unwrap();
        assert_eq!(s.snapshot().status, "loading");
        let first = s.snapshot().pid.unwrap();
        assert!(s.start().unwrap_err().contains("重复"));
        ready(&s);
        println!(
            "READY pid={first} GPU={}",
            serde_json::to_string(&s.snapshot().gpu).unwrap()
        );
        assert!(!s.snapshot().gpu.is_empty());
        s.restart().unwrap();
        let second = s.snapshot().pid.unwrap();
        assert_ne!(first, second);
        ready(&s);
        println!("RESTART READY pid={second}");
        s.stop().unwrap();
        assert_eq!(s.snapshot().status, "stopped");
        assert!(s.snapshot().pid.is_none());
        assert!(TcpListener::bind("127.0.0.1:8080").is_ok());
        std::thread::sleep(Duration::from_secs(2));
        println!(
            "GPU before={} after={}",
            serde_json::to_string(&before).unwrap(),
            serde_json::to_string(&read_gpu()).unwrap()
        );
        println!("logs={}", s.dir.display());
    }
}
fn main() {
    if process::run_signal_helper() {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .setup(|app| {
            app.manage(settings::PickerState(std::sync::atomic::AtomicBool::new(
                false,
            )));
            app.manage(PopupAnchor(Mutex::new(None)));
            if let Some(w) = app.get_webview_window("main") {
                if let Ok(hwnd) = w.hwnd() {
                    let preference: u32 = 2; // Windows 11 native rounded corners.
                    unsafe {
                        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                            hwnd.0 as _,
                            33,
                            &preference as *const _ as _,
                            4,
                        );
                    }
                }
            }
            let dir = app.path().app_local_data_dir()?;
            fs::create_dir_all(&dir)?;
            if !dir.join("config.json").exists() {
                fs::write(
                    dir.join("config.json"),
                    serde_json::to_string_pretty(&Config::default())?,
                )?;
            } else if let Ok(mut config) =
                serde_json::from_slice::<Config>(&fs::read(dir.join("config.json"))?)
            {
                if config.migrate_engine() {
                    fs::write(
                        dir.join("config.json"),
                        serde_json::to_string_pretty(&config)?,
                    )?;
                }
            }
            let svc = Arc::new(Service {
                inner: Mutex::new(Inner {
                    child: None,
                    job: None,
                    status: "stopped".into(),
                    error: None,
                    since: Instant::now(),
                    generation: 0,
                    gpu: vec![],
                    running_config: None,
                    launch_requested_port: None,
                }),
                operation: Mutex::new(()),
                dir,
                client: reqwest::blocking::Client::builder()
                    .no_proxy()
                    .timeout(Duration::from_millis(1000))
                    .build()?,
            });
            app.manage(svc.clone());
            let open = MenuItem::with_id(app, "open", "打开面板", true, None::<&str>)?;
            let start = MenuItem::with_id(app, "start", "启动", true, None::<&str>)?;
            let stop = MenuItem::with_id(app, "stop", "停止", false, None::<&str>)?;
            let restart = MenuItem::with_id(app, "restart", "重启", false, None::<&str>)?;
            let exit = MenuItem::with_id(app, "exit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &start, &stop, &restart, &exit])?;
            TrayIconBuilder::with_id("prism")
                .icon(icon("stopped"))
                .tooltip("PrismML · 未启动")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        position,
                        ..
                    } = event
                    {
                        show_at(tray.app_handle(), Some(position))
                    }
                })
                .on_menu_event(|app, event| {
                    let id = event.id.as_ref();
                    if id == "open" {
                        show(app);
                        return;
                    }
                    let svc = app.state::<Arc<Service>>().inner().clone();
                    let app = app.clone();
                    let id = id.to_string();
                    std::thread::spawn(move || {
                        let result = match id.as_str() {
                            "start" => svc.start(),
                            "stop" => svc.stop(),
                            "restart" => svc.restart(),
                            "exit" => {
                                let r = svc.stop();
                                if r.is_ok() {
                                    app.exit(0)
                                }
                                r
                            }
                            _ => Ok(()),
                        };
                        if let Err(e) = result {
                            svc.log(&e);
                            show(&app);
                        }
                    });
                })
                .build(app)?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut previous = String::new();
                loop {
                    let tick = Instant::now();
                    svc.poll();
                    let s = svc.snapshot();
                    if previous != s.status {
                        if let Some(tray) = handle.tray_by_id("prism") {
                            let _ = tray.set_icon(Some(icon(&s.status)));
                            let _ = tray.set_tooltip(Some(format!("PrismML · {}", s.status)));
                        }
                        let active = s.pid.is_some();
                        let stopping = s.status == "stopping";
                        let _ = start.set_enabled(!active && !stopping);
                        let _ = stop.set_enabled(active && !stopping);
                        let _ = restart.set_enabled(active && !stopping);
                        previous = s.status;
                    }
                    std::thread::sleep(Duration::from_secs(2).saturating_sub(tick.elapsed()));
                }
            });
            show(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(false) = event {
                if !window
                    .app_handle()
                    .state::<settings::PickerState>()
                    .0
                    .load(std::sync::atomic::Ordering::SeqCst)
                {
                    let _ = window.hide();
                }
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            start_service,
            stop_service,
            restart_service,
            settings::read_settings,
            settings::scan_models,
            settings::save_settings,
            settings::choose_model_directory,
            settings::copy_api,
            settings::open_webui
        ])
        .build(tauri::generate_context!())
        .expect("无法初始化 PrismML Tray")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let _ = app.state::<Arc<Service>>().stop();
            }
        });
}
