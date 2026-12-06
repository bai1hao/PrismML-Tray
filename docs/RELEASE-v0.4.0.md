# PrismML Tray v0.4.0

## 本次更新

- 新增推理参数：上下文总容量、GPU 卸载层数、并发槽位、最大生成 Token、Flash Attention、Jinja 与 MTP 草稿参数。
- 新增采样参数：Temperature、Top P、Top K、Min P。
- 自动寻找空闲端口：默认开启，从首选端口向上最多探测 100 个候选（不超过 65535），不影响占用端口的其他程序；可关闭后严格使用固定端口。
- 显示、健康检查、复制 API 与打开 WebUI 始终使用实际运行端口。
- 所有布尔选项改为柔和绿色的滑动开关，支持键盘操作与减少动态效果设置。
- 保存配置后重启生效，保留面板未管理的额外启动参数。

## 下载运行

下载 `PrismML-Tray_0.4.0_windows-x64-portable.zip`，完整解压后运行 `PrismML-Tray.exe`。包内含 EXE、engine 运行库和中文使用说明，无需 Node.js、Rust 或编译工具。

升级前先通过旧版托盘右键“退出”，再解压运行新版；模型与现有本地配置可继续使用。模型权重和显卡驱动不在包内。

运行要求：Windows 11 x64、WebView2 Runtime、兼容 CUDA 13 运行库的 NVIDIA 驱动。当前 GPU 实测环境为 RTX 4070 Ti SUPER 16 GB。

上下文是服务端输入和输出的总容量；Cherry Studio 的最大输入/输出限制仍需在客户端单独设置。扩大上下文会增加显存占用。自动端口探测与引擎实际绑定之间仍可能被其他进程抢占，此时会明确报告失败。

## 验证

13 项普通后端测试通过；真实模型 CPU 模式测试验证占用 20000 时自动选择 20001、健康检查成功、端口修改重启生效并释放端口。使用 CPU 测试避免争用正在运行的 GPU 服务。浏览器模拟桥接检查模型、推理与采样视图无页面滚动条；不声称已完成全部原生点击验收。

软件未代码签名；如出现安全告警应核实，不要直接关闭安全防护。逐文件清单、第三方声明与许可随包提供，外部 `.sha256` 文件用于核对整个 ZIP。

本工具为第三方托盘工具。官方引擎：[PrismML-Eng/llama.cpp](https://github.com/PrismML-Eng/llama.cpp)；官方示例：[Bonsai-demo](https://github.com/PrismML-Eng/Bonsai-demo)；[官方模型下载](https://huggingface.co/prism-ml/Ternary-Bonsai-2.5-27B-GGUF)。
