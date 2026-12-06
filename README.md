# PrismML Tray

Windows 11 本地 PrismML 服务托盘工具。默认白色主题，可切换石墨灰夜间模式。380 × 440 浮层从托盘图标附近打开，点击外部自动收起，不占用任务栏位置。

0.4.0新增推理/采样参数设置和滑动开关：上下文、GPU 层数、并发槽位、最大生成 Token、Temperature、Top P/K、Min P、Flash Attention、Jinja、MTP 草稿参数。保存后重启生效，未在面板中管理的额外启动参数会保留。上下文是服务端输入与输出的总容量，Cherry Studio 的最大输入/输出限制仍由客户端配置。

默认开启端口自动寻找：首选端口占用时向上递增，最多探测 100 个端口（不超过 65535），不终止占用者；关闭开关时严格使用配置端口并在占用时报告错误。面板和快捷操作跟随实际运行端口；配置保存的是首选端口。极端情况下，探测与引擎实际绑定之间仍可能发生其他程序抢占，此时会明确启动失败，不会宣称服务已就绪。

本项目是独立开发的第三方 Windows 托盘控制工具，推理功能由 PrismML 的定制版 llama.cpp 提供。项目不代表 PrismML 官方，也不修改模型权重。

**0.4.1 修复：参数保存后恢复旧值的问题。使用 0.4.0 的用户请升级后重新保存一次参数。**

## PrismML 官方项目

- [PrismML 定制推理引擎：PrismML-Eng/llama.cpp](https://github.com/PrismML-Eng/llama.cpp)
- [PrismML 官方示例与运行说明：Bonsai-demo](https://github.com/PrismML-Eng/Bonsai-demo)
- [Bonsai 2.5 27B 官方 GGUF 模型](https://huggingface.co/prism-ml/Ternary-Bonsai-2.5-27B-GGUF)

当前验证的 PTQ1_0 MTP 配置使用 PrismML 定制引擎，请按对应官方模型与引擎说明选择版本，不要混用普通 llama.cpp 的 EXE、GGML DLL 与此引擎。内置引擎版本和逐文件哈希见 [引擎清单](docs/engine-manifest.json)。

## 下载与运行

**普通用户下载：[最新版本的 Windows 便携完整包](https://github.com/bai1hao/PrismML-Tray/releases/latest)。** 选择名称包含 `windows-x64-portable.zip` 的附件；解压后双击 `PrismML-Tray.exe`，再在“模型与端口”中选择已下载的模型与视觉模块。无需安装 Node.js、Rust 或编译项目。NVIDIA 驱动与 Windows WebView2 Runtime 需可用，GGUF 模型单独下载。

![主面板示例](docs/images/panel.png)

![模型与端口设置示例](docs/images/settings.png)

| 交付内容 | 用途 |
| --- | --- |
| 本地构建安装包 | 可自行构建；当前公开版本优先提供便携完整包 |
| `PrismML-Tray_0.4.1_windows-x64-portable.zip` | 面向普通用户：EXE、engine、中文使用说明与第三方声明，解压即可运行 |
| `PrismML-Tray_0.4.1_dev-full.zip` | 完整托盘源码、29 个引擎 EXE/DLL、构建锁文件、中文文档及第三方声明 |

完整开发包解压后已有 `src-tauri/engine`，无需自行寻找这些运行库。开发包不包含 GGUF 模型、NVIDIA 驱动、Node.js、Rust、C++ 工具链和 npm/Cargo 依赖缓存；首次安装开发依赖需要联网。模型请从上方官方链接获取，启动后通过“模型与端口”选择实际位置。

GitHub 的源码仓库保持轻量；运行库随便携完整包提供，完整开发包是可选交付物。因此 GitHub 自动生成的 Source code 压缩包不是可以直接运行的软件。完整开发包包含托盘工具的源码，推理引擎本身的 C/C++ 源码请访问上方官方仓库。

## 使用

解压便携包后双击 `PrismML-Tray.exe`（本地工程对应 `release/PrismML-Tray.exe`）。点击启动服务；状态经过“正在加载模型”后，仅在 HTTP 健康检查成功时显示“运行中”。停止、重启也可在托盘右键菜单操作。关闭面板不会停止服务；托盘菜单的“退出”会先清理本应用的推理进程树。

不接管已经运行的 llama-server。8080 已被其他实例占用时会报错，需要由原启动方停止该实例。不会下载、替换引擎或模型，也不会自动打开浏览器。

## 一体目录（0.2.0）

```text
release/
├─ PrismML-Tray.exe
└─ engine/
   ├─ llama-server.exe
   └─ 配套 DLL
```

程序使用随软件提供的现有 PrismML 定制引擎，默认从 EXE 旁的 `engine` 目录启动，不再依赖 `D:\AI\llama-prism`。移动软件时请移动 EXE 和整个 engine 目录。模型和视觉模块继续使用原模型目录，不重复打包。

配置中的 `executable` 为 `engine\llama-server.exe`、`working_directory` 为 `engine`，均相对于软件 EXE 解析，与快捷方式的起始位置无关。升级时自动将原默认引擎位置迁移为上述相对路径；手工配置的其他绝对引擎路径保留。安装包自动安装、卸载随包引擎文件，模型文件保持原位置。

## 配置与日志

0.4.0 起可点击标题栏的调节图标打开“模型与端口”：使用文件夹按钮选择直接包含 GGUF 文件的目录，选择语言模型与视觉模块，输入 1–65535 的端口并保存。无效文件及已占用端口会被拒绝。此入口保留其他启动参数（包含当前 MTP 参数），切换模型时请使用与现有参数兼容的模型。

运行中保存配置不会中断服务；面板会提示重启后生效。健康检查、显示地址及快捷按钮继续使用当前进程的端口，重启成功后才切换为新端口。

底部“复制 API”复制已就绪服务的根地址，例如 `http://127.0.0.1:8080`，可直接填 Cherry Studio 的 OpenAI 根地址；需要标准 OpenAI SDK Base URL 时在后面加 `/v1`。“打开 WebUI”使用默认浏览器打开同一服务的根页面。两项操作在服务就绪后可用，服务启动时不会自动打开浏览器。

首次启动生成 `%LOCALAPPDATA%\local.prismml.tray\config.json`，可直接编辑路径、端口、加载超时和参数。下次启动服务时读取配置。初始配置副本见 `config.example.json`。模型和 mmproj 使用独立字段，主机固定为 127.0.0.1；请不要在 args 中重复设置模型、主机、端口。

同目录的 `app.log` 记录生命周期，`server.log` 保存引擎标准输出与错误输出；引擎日志超过 10 MB 时在下次启动轮换为 `server.previous.log`。显存通过系统的 nvidia-smi 获取，表示整张显卡，包括其他程序的占用，每 2 秒刷新。

默认模型为 `Ternary-Bonsai-2.5-27B-PTQ1_0-mtp.gguf`，默认启用 `--jinja --spec-type draft-mtp --spec-draft-n-max 3 --spec-draft-p-min 0.1`。视觉模块、原有推理参数和 `http://127.0.0.1:8080` 保持不变；运行时不需要旧版非 MTP 模型，不会在 MTP 加载失败时回退旧模型。

## 进程保护

Rust 使用 Windows CreateProcessW，以隐藏控制台、暂停状态创建服务，在恢复执行前分配到独立 Job Object。停止时只向该服务专属控制台发送 Ctrl+C，等待 8 秒；超时仅终止所持 Job Object。重启等待进程树退出后再创建服务。Job Object 配置 kill-on-close，应用异常退出时也会释放其持有的进程。所有生命周期操作串行化。无需管理员权限。

## 开发与构建

开发需要 Node.js、Rust MSVC 工具链、Visual Studio C++ Build Tools、Windows SDK。最终用户不需要 Node.js 或 Python，使用 Windows 的 WebView2 Runtime。

本地构建前，`src-tauri/engine` 需要包含现有定制版的 `llama-server.exe` 与配套 DLL（当前本机已准备好）。Tauri 的 resources 映射会将其复制到构建输出和安装包的 `engine` 子目录；该目录不纳入 Git。不要下载普通 llama.cpp 替代。

```powershell
npm ci
npm run tauri dev
npm run tauri build
cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture
# 会实际占用 GPU；先停止现有 8080 服务
cargo test --manifest-path src-tauri/Cargo.toml real_prismml_lifecycle -- --ignored --nocapture
# 在另一终端启动 npm run dev -- --port 1421 后，使用系统 Edge 检查布局
node tests/visual.mjs
```

构建产物位于 `src-tauri/target/release`，NSIS 安装包位于其 `bundle/nsis` 子目录。安装目标为当前用户。

## 完整开发包的生成

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-dev.ps1
```

脚本按明确的文件清单打包源码和 `src-tauri/engine`，排除模型、依赖缓存、安装包、日志、个人交接文件及本机验收记录；输出到 `release/PrismML-Tray_0.4.1_dev-full.zip`。包内包含文件级 SHA256 清单，打包后会逐项读取压缩内容校验哈希。

## 第三方声明与发布

请阅读 [第三方声明](THIRD_PARTY_NOTICES.md) 和 [GitHub 发布说明](docs/PUBLISHING.md)。托盘源码、PrismML/llama.cpp、CUDA 运行库及模型各自适用其对应的许可，不应将整个开发包笼统标记为同一开源许可证。

## 已知打包与验收情况

2026-12-06，本机安全软件拦截了 Tauri 下载的 `nsis_tauri_utils.dll`。组件下载地址为 Tauri 官方仓库发布页：<https://github.com/tauri-apps/nsis-tauri-utils/releases/tag/nsis_tauri_utils-v0.6.1>。构建工具记录了归档哈希校验；仍存的 amd64-unicode、x86-unicode DLL 与随包校验清单一致，但这不能单独证明被隔离文件安全。

没有恢复隔离文件、添加白名单或修改系统安全设置。便携主程序与 NSIS 安装包分开交付；安装包未实际安装验证，保留该告警待安全核查。当前软件未做代码签名。
