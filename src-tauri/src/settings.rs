use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
pub struct PickerState(pub AtomicBool);
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Arc<Service>, String, String, String) {
        let mut c = Config::default();
        c.auto_port = false;
        let s = crate::tests::fixture(&c);
        let directory = s.dir.join("models");
        fs::create_dir_all(&directory).unwrap();
        let model = directory.join("model-mtp.gguf");
        let mmproj = directory.join("mmproj.gguf");
        fs::write(&model, b"fixture").unwrap();
        fs::write(&mmproj, b"fixture").unwrap();
        (
            s,
            directory.to_string_lossy().into(),
            model.to_string_lossy().into(),
            mmproj.to_string_lossy().into(),
        )
    }
    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }
    #[test]
    fn full_save_persists_tuning_and_auto_port_to_disk() {
        let (service, dir, model, mmproj) = fixture();
        let mut original = service.raw_config().unwrap();
        original.args.extend(["--threads".into(), "8".into()]);
        fs::write(
            service.dir.join("config.json"),
            serde_json::to_vec(&original).unwrap(),
        )
        .unwrap();
        let mut p = crate::parameters::Parameters::read(&original.args);
        p.context = 65536;
        p.temperature = 0.7;
        p.top_p = 0.8;
        p.gpu_layers = 45;
        p.flash = false;
        p.jinja = false;
        p.draft_max = 5;
        p.draft_min = 0.2;
        service
            .save_full_settings(dir, model, mmproj, free_port(), Some(true), Some(p.clone()))
            .unwrap();
        let saved: Config =
            serde_json::from_slice(&fs::read(service.dir.join("config.json")).unwrap()).unwrap();
        assert!(saved.auto_port);
        assert!(crate::parameters::Parameters::read(&saved.args) == p);
        assert_eq!(saved.executable, original.executable);
        assert!(saved.args.windows(2).any(|w| w == ["--threads", "8"]));
        // A second edit and fresh disk read must not restore the previous value.
        p.context = 49152;
        let directory = PathBuf::from(&saved.model)
            .parent()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        service
            .save_full_settings(
                directory,
                saved.model,
                saved.mmproj,
                saved.port,
                Some(false),
                Some(p.clone()),
            )
            .unwrap();
        let reopened = service.raw_config().unwrap();
        assert!(!reopened.auto_port);
        assert!(crate::parameters::Parameters::read(&reopened.args) == p);
    }
    #[test]
    #[ignore = "loads the real MTP model and verifies a live port change"]
    fn real_model_port_change() {
        let mut config = Config::default();
        let busy = (20000..20100)
            .find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok())
            .unwrap();
        config.port = busy.local_addr().unwrap().port();
        config.auto_port = true;
        // Exercise real port fallback without competing with the user's live GPU service.
        let mut parameters = crate::parameters::Parameters::read(&config.args);
        parameters.gpu_layers = 0;
        parameters.context = 512;
        config.args = parameters.apply(&config.args).unwrap();
        config.args.push("--no-mmproj-offload".into());
        let service = crate::tests::fixture(&config);
        struct Stop(Arc<Service>);
        impl Drop for Stop {
            fn drop(&mut self) {
                let _ = self.0.stop();
            }
        }
        let _cleanup = Stop(service.clone());
        service.start().unwrap();
        crate::tests::ready(&service);
        let original = service.running_api().unwrap();
        assert_ne!(original, format!("http://127.0.0.1:{}", config.port));
        assert!(!service.snapshot().pending_restart);
        let new_port = free_port();
        let directory = PathBuf::from(&config.model)
            .parent()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        service
            .save_model_settings(
                directory,
                config.model.clone(),
                config.mmproj.clone(),
                new_port,
            )
            .unwrap();
        service.poll();
        assert_eq!(service.snapshot().status, "running");
        assert_eq!(service.running_api().unwrap(), original);
        assert!(service.snapshot().pending_restart);
        service.restart().unwrap();
        crate::tests::ready(&service);
        assert_eq!(
            service.running_api().unwrap(),
            format!("http://127.0.0.1:{new_port}")
        );
        assert!(!service.snapshot().pending_restart);
        service.stop().unwrap();
        assert!(service.running_api().is_err());
        assert!(TcpListener::bind(("127.0.0.1", new_port)).is_ok());
        println!(
            "LIVE PORT CHANGE OK: {original} -> http://127.0.0.1:{new_port}; logs={}",
            service.dir.display()
        );
    }
    #[test]
    fn settings_preserve_engine_and_arguments() {
        let (s, dir, model, mmproj) = fixture();
        let before = s.raw_config().unwrap();
        s.save_model_settings(dir.clone(), model.clone(), mmproj.clone(), free_port())
            .unwrap();
        let after = s.raw_config().unwrap();
        assert_eq!(before.executable, after.executable);
        assert_eq!(before.working_directory, after.working_directory);
        assert_eq!(before.args, after.args);
        assert_eq!(after.model, model);
        assert_eq!(after.mmproj, mmproj);
        assert_eq!(scan(&dir).unwrap().len(), 2);
    }
    #[test]
    fn rejected_changes_do_not_modify_config() {
        let (s, dir, model, mmproj) = fixture();
        let before = fs::read(s.dir.join("config.json")).unwrap();
        let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(s
            .save_model_settings(
                dir.clone(),
                model.clone(),
                mmproj.clone(),
                occupied.local_addr().unwrap().port()
            )
            .unwrap_err()
            .contains("已被占用"));
        assert!(s
            .save_model_settings(dir.clone(), model.clone(), mmproj.clone(), 0)
            .is_err());
        let outside = s.dir.join("outside.gguf");
        fs::write(&outside, b"fixture").unwrap();
        assert!(s
            .save_model_settings(dir, outside.to_string_lossy().into(), mmproj, free_port())
            .is_err());
        assert_eq!(before, fs::read(s.dir.join("config.json")).unwrap());
    }
    #[test]
    fn running_endpoint_remains_until_restart() {
        let (s, dir, model, mmproj) = fixture();
        let active = s.config().unwrap();
        {
            let mut inner = s.inner.lock().unwrap();
            inner.running_config = Some(active.clone());
            inner.status = "running".into();
        }
        s.save_model_settings(dir, model, mmproj, free_port())
            .unwrap();
        assert_eq!(
            s.running_api().unwrap(),
            format!("http://127.0.0.1:{}", active.port)
        );
        assert!(s.snapshot().pending_restart);
        assert_eq!(s.snapshot().api_base, s.running_api().unwrap());
        s.inner.lock().unwrap().status = "stopped".into();
        assert!(s.running_api().is_err());
    }
}
#[derive(Serialize)]
pub struct SettingsView {
    directory: String,
    model: String,
    mmproj: String,
    port: u16,
    files: Vec<String>,
    auto_port: bool,
    parameters: crate::parameters::Parameters,
}
fn scan(directory: &str) -> Result<Vec<String>, String> {
    let dir = PathBuf::from(directory);
    if !dir.is_dir() {
        return Err("模型目录不存在".into());
    }
    let mut files = vec![];
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.is_file()
            && p.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("gguf"))
        {
            files.push(p.to_string_lossy().into_owned())
        }
    }
    files.sort();
    Ok(files)
}
impl Service {
    fn raw_config(&self) -> Result<Config, String> {
        serde_json::from_slice(&fs::read(self.dir.join("config.json")).map_err(|e| e.to_string())?)
            .map_err(|e| format!("配置文件格式错误：{e}"))
    }
    #[cfg(test)]
    fn save_model_settings(
        &self,
        directory: String,
        model: String,
        mmproj: String,
        port: u16,
    ) -> Result<(), String> {
        self.save_full_settings(directory, model, mmproj, port, None, None)
    }
    fn save_full_settings(
        &self,
        directory: String,
        model: String,
        mmproj: String,
        port: u16,
        auto_port: Option<bool>,
        parameters: Option<crate::parameters::Parameters>,
    ) -> Result<(), String> {
        let _op = self.operation.lock().unwrap();
        let mut config = self.raw_config()?;
        if let Some(auto) = auto_port {
            config.auto_port = auto;
        }
        if let Some(p) = parameters {
            config.args = p.apply(&config.args)?;
        }
        if port == 0 {
            return Err("端口必须为 1–65535".into());
        }
        let dir = fs::canonicalize(&directory).map_err(|_| "模型目录不存在")?;
        for (label, path) in [("语言模型", &model), ("视觉模块", &mmproj)] {
            let p = fs::canonicalize(path).map_err(|_| format!("{label}文件不存在"))?;
            if !p.is_file()
                || p.parent() != Some(dir.as_path())
                || !p
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
            {
                return Err(format!("{label}必须是所选目录中的 GGUF 文件"));
            }
        }
        if model == mmproj {
            return Err("语言模型和视觉模块不能选择同一文件".into());
        }
        let own_port = self
            .inner
            .lock()
            .unwrap()
            .running_config
            .as_ref()
            .map(|c| c.port);
        if !config.auto_port && own_port != Some(port) {
            let _probe = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))
                .map_err(|_| format!("端口 {port} 已被占用"))?;
        }
        config.model = model;
        config.mmproj = mmproj;
        config.port = port;
        let temp = self.dir.join("config.json.tmp");
        fs::write(
            &temp,
            serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        fs::rename(temp, self.dir.join("config.json")).map_err(|e| e.to_string())?;
        if self.raw_config()? != config {
            return Err("配置写入后校验失败，请重试".into());
        }
        self.log("model directory / port settings saved");
        Ok(())
    }
    fn running_api(&self) -> Result<String, String> {
        let i = self.inner.lock().unwrap();
        if i.status != "running" {
            return Err("请先启动服务并等待模型就绪".into());
        }
        Ok(format!(
            "http://127.0.0.1:{}",
            i.running_config.as_ref().ok_or("服务尚未启动")?.port
        ))
    }
}
#[tauri::command]
pub fn read_settings(s: tauri::State<Arc<Service>>) -> Result<SettingsView, String> {
    let c = s.raw_config()?;
    let directory = PathBuf::from(&c.model)
        .parent()
        .ok_or("模型目录无效")?
        .to_string_lossy()
        .into_owned();
    let files = scan(&directory).unwrap_or_default();
    Ok(SettingsView {
        directory,
        model: c.model,
        mmproj: c.mmproj,
        port: c.port,
        files,
        auto_port: c.auto_port,
        parameters: crate::parameters::Parameters::read(&c.args),
    })
}
#[tauri::command]
pub fn scan_models(directory: String) -> Result<Vec<String>, String> {
    scan(&directory)
}
#[tauri::command]
pub async fn save_settings(
    s: tauri::State<'_, Arc<Service>>,
    directory: String,
    model: String,
    mmproj: String,
    port: u16,
    auto_port: Option<bool>,
    parameters: Option<crate::parameters::Parameters>,
) -> Result<(), String> {
    let s = s.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        s.save_full_settings(directory, model, mmproj, port, auto_port, parameters)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn choose_model_directory(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let window = app.get_webview_window("main").ok_or("面板不存在")?;
    let handle = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
    app.state::<PickerState>().0.store(true, Ordering::SeqCst);
    let result = tauri::async_runtime::spawn_blocking(move || pick_directory(handle))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
    app.state::<PickerState>().0.store(false, Ordering::SeqCst);
    let _ = window.show();
    let _ = window.set_focus();
    result
}
fn pick_directory(handle: usize) -> Result<Option<String>, String> {
    unsafe {
        use windows::Win32::{Foundation::HWND, System::Com::*, UI::Shell::*};
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        struct Com;
        impl Drop for Com {
            fn drop(&mut self) {
                unsafe { CoUninitialize() }
            }
        }
        let _com = Com;
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.to_string())?;
        dialog
            .SetOptions(
                dialog.GetOptions().map_err(|e| e.to_string())?
                    | FOS_PICKFOLDERS
                    | FOS_FORCEFILESYSTEM
                    | FOS_PATHMUSTEXIST,
            )
            .map_err(|e| e.to_string())?;
        if let Err(e) = dialog.Show(Some(HWND(handle as _))) {
            if e.code().0 as u32 == 0x800704c7 {
                return Ok(None);
            }
            return Err(e.to_string());
        }
        let path = dialog
            .GetResult()
            .map_err(|e| e.to_string())?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| e.to_string())?;
        let value = path.to_string().map_err(|e| e.to_string());
        CoTaskMemFree(Some(path.0 as _));
        Ok(Some(value?))
    }
}
#[tauri::command]
pub fn copy_api(s: tauri::State<Arc<Service>>, window: tauri::WebviewWindow) -> Result<(), String> {
    let url = s.running_api()?;
    let text: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
    unsafe {
        use windows::Win32::{
            Foundation::{GlobalFree, HANDLE},
            System::{DataExchange::*, Memory::*},
        };
        let owner = window.hwnd().map_err(|e| e.to_string())?;
        OpenClipboard(Some(owner)).map_err(|e| format!("剪贴板暂不可用：{e}"))?;
        struct Clipboard;
        impl Drop for Clipboard {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseClipboard();
                }
            }
        }
        let _clipboard = Clipboard;
        let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2).map_err(|e| e.to_string())?;
        let pointer = GlobalLock(memory);
        if pointer.is_null() {
            let _ = GlobalFree(Some(memory));
            return Err("无法写入剪贴板".into());
        }
        std::ptr::copy_nonoverlapping(text.as_ptr(), pointer as *mut u16, text.len());
        let _ = GlobalUnlock(memory);
        if let Err(e) =
            EmptyClipboard().and_then(|_| SetClipboardData(13, Some(HANDLE(memory.0))).map(|_| ()))
        {
            let _ = GlobalFree(Some(memory));
            return Err(e.to_string());
        }
        Ok(())
    }
}
#[tauri::command]
pub fn open_webui(s: tauri::State<Arc<Service>>) -> Result<(), String> {
    let url = s.running_api()?;
    unsafe {
        use windows::{
            core::PCWSTR,
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        let wide: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
        let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let result = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        if result.0 as isize <= 32 {
            return Err("无法打开默认浏览器".into());
        }
    }
    Ok(())
}
