PrismML Tray 0.4.0 · Windows x64 便携完整包

这是给普通用户直接运行的软件包，无需安装 Node.js、Rust 或编译代码。

使用方法：
1. 将整个 ZIP 解压到一个目录；不要只在压缩软件里双击 EXE。
2. 保持 PrismML-Tray.exe 与 engine 文件夹相邻，双击 EXE。
3. 点击标题栏调节图标，选择模型目录、语言模型、视觉模块；端口默认 8080。
4. 点击“启动服务”，等待“运行中”；此后可点击“复制 API”或“打开 WebUI”。
5. X 或点击窗口外部会收起面板，服务继续运行。点击任务栏右下角托盘图标可重新打开；托盘右键“退出”会停止本软件启动的服务。

运行要求：Windows 11 x64、WebView2 Runtime、适配随包 CUDA 13 运行库的 NVIDIA 显卡驱动。当前实测 RTX 4070 Ti SUPER 16GB；未测试的显卡/驱动组合不保证兼容。驱动和 GGUF 模型不在包内。

默认模型：Ternary-Bonsai-2.5-27B-PTQ1_0-mtp.gguf
视觉模块：Ternary-Bonsai-2.5-27B-mmproj-BF16.gguf
默认启用 MTP，32K 上下文，监听 127.0.0.1:8080。其他模型可能需要兼容的启动参数，勿直接混用。

模型下载：https://huggingface.co/prism-ml/Ternary-Bonsai-2.5-27B-GGUF
PrismML 官方引擎：https://github.com/PrismML-Eng/llama.cpp
官方示例：https://github.com/PrismML-Eng/Bonsai-demo
本工具仓库：https://github.com/bai1hao/PrismML-Tray

本软件是独立第三方托盘工具，不代表 PrismML 或 NVIDIA 官方。引擎与运行库已放在 engine 目录，不需要另建 llama-prism 目录；移动软件时一起移动 EXE 和 engine。
配置、日志：%LOCALAPPDATA%\local.prismml.tray 。软件不自动下载模型或打开浏览器。
“复制 API”复制服务根地址；标准 OpenAI SDK 可在地址后添加 /v1。

第三方组件版权和条款见 THIRD_PARTY_NOTICES.md 与 licenses 文件夹；NVIDIA 运行库按相应 NVIDIA 条款提供。程序未代码签名，杀毒告警应核实，不要直接关闭安全防护。
PACKAGE-MANIFEST.json 是逐文件 SHA256 清单，.sha256 文件校验整个 ZIP。

0.4.0 新增：推理/采样参数设置和滑动开关。端口自动寻找默认开启，从首选值向上最多尝试100个端口。API/WebUI 使用实际端口，运行中更改参数需重启服务。
