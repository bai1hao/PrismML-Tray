# PrismML Tray v0.3.0

Windows 11 本地 PrismML 推理服务托盘工具。

## 普通用户下载

下载 `PrismML-Tray_0.3.0_windows-x64-portable.zip`，将整个包解压后双击 `PrismML-Tray.exe`。EXE 与 engine 运行库已在同一目录，**无需安装 Node.js、Rust 或编译代码**。

模型文件单独从 [PrismML 官方模型页](https://huggingface.co/prism-ml/Ternary-Bonsai-2.5-27B-GGUF) 获取；打开标题栏“模型与端口”选择模型与视觉模块。

## 功能

- 系统托盘管理：启动、停止、重启，仅清理本工具创建的进程树。
- 白色主题、石墨灰夜间模式，380×440 浮层，外部点击收起。
- 进程状态与 HTTP 健康检查确认模型就绪。
- 整张显卡显存监控，每 2 秒刷新。
- 模型目录与端口配置，运行中修改在重启后生效。
- 一键复制当前 API 根地址、一键手动打开引擎 WebUI。
- 默认启用 Bonsai 2.5 27B PTQ1_0 MTP。

## 运行要求与限制

- Windows 11 x64、WebView2 Runtime、兼容随包 CUDA 13 运行库的 NVIDIA 驱动。当前实测 RTX 4070 Ti SUPER 16 GB。
- 不包含模型权重和显卡驱动。
- 程序未代码签名；如出现安全软件告警应核实来源，不要直接关闭安全防护。
- 真实模型加载、重启、停止和运行中端口切换已测试；部分原生交互及安装向导尚未完成自动点击验收。
- 此项目是第三方托盘工具，不代表 PrismML 官方。引擎来源：[PrismML-Eng/llama.cpp](https://github.com/PrismML-Eng/llama.cpp)，运行参考：[Bonsai-demo](https://github.com/PrismML-Eng/Bonsai-demo)。第三方组件条款随包提供。

完整性校验：下载对应 `.sha256` 文件，或使用 PowerShell 的 `Get-FileHash -Algorithm SHA256` 比对。ZIP 内还有逐文件哈希清单。
