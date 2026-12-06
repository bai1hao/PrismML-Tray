# GitHub 发布与完整开发包

当前版本 0.4.0。此目录是独立的 Tauri 2 / React / Rust 托盘项目；仓库地址为 https://github.com/bai1hao/PrismML-Tray 。

## 与官方项目的关系

中文 README 已链接 PrismML 官方引擎、官方示例和模型页。项目是依赖官方引擎的独立第三方工具，不能标为 PrismML 官方软件，也不是从其源码派生出的 GitHub Fork。

初始化本项目 Git 后，可添加便于查阅的额外 remote：

```powershell
git remote add prismml https://github.com/PrismML-Eng/llama.cpp.git
```

`origin` 应指向发布者自己的 PrismML Tray 仓库；`prismml` 仅记录依赖来源，不应向官方仓库推送，不必把引擎历史合并进托盘仓库，也不会因此创建 GitHub 的 Fork 关系。

## 提交与附件

提交源码、锁文件、README、第三方说明、文档、图标及打包脚本。`.gitignore` 排除 engine 二进制、GGUF、构建目录、node_modules、release、历史安装包和个人交接文件。

单独上传到 GitHub Releases：

- `PrismML-Tray_0.4.0_windows-x64-portable.zip`：面向用户的免安装完整软件包，包含 EXE、engine、使用说明和第三方声明。`scripts/package-portable.ps1` 可重新生成。`dev-full.zip` 是可选开发资料，不是普通用户的主要下载项。
- 完整安装包、相应校验文件（如选择发布安装版）。

发布时保留 THIRD_PARTY_NOTICES.md 和 licenses 中的组件声明。托盘源码目前没有另行添加开源许可；公开可见不代表整个包均受同一开源许可证授权。已知本机曾出现 NSIS 辅助组件杀毒告警，不要通过关闭安全软件、白名单或恢复隔离来掩盖问题；保留构建与验收限制说明。

## 生成与校验

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-dev.ps1
```

包内的 PACKAGE-MANIFEST.json 列出所有打包文件的相对路径、字节数和 SHA256（不含清单自身的递归哈希）。脚本会从 ZIP 中流式读取每项内容，核对大小、哈希和条目数，再输出外部 SHA256 文件。没有携带 Node.js/Rust 编译环境或 npm/Cargo 缓存，首次恢复依赖需要联网。
