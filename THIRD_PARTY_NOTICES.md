# 第三方组件与来源

PrismML Tray 是第三方托盘控制工具，未声称获得 PrismML 或 NVIDIA 的官方背书。

## PrismML llama.cpp 引擎

- 官方源代码：https://github.com/PrismML-Eng/llama.cpp
- 官方示例：https://github.com/PrismML-Eng/Bonsai-demo
- 随包二进制报告版本：`0.7.0-dev`，build `12303`，commit `ba8becbe8`，Windows AMD64。
- 对应提交许可证原文：[PrismML-llama.cpp-MIT.txt](licenses/PrismML-llama.cpp-MIT.txt)。该文件从官方仓库对应提交获取，保留版权和许可原文。
- 文件名、大小、SHA256 及可读取的文件版本记录在 [engine-manifest.json](docs/engine-manifest.json)。本开发包中的二进制来源于本项目已实际测试的现有引擎副本，并非本次从官方源码重新编译；本机未保留最初下载归档及完整依赖许可包，发布时应进一步核对其来源归档和原始第三方声明。
- 固定提交中可识别的依赖 LICENSE/NOTICE 文本附于 `licenses/upstream`；其中包括 cpp-httplib、JSON、哈希和 WebUI 供应商声明。对应源代码仍位于官方仓库。

## NVIDIA CUDA 运行库

`cublas64_13.dll`、`cublasLt64_13.dll` 和 `cudart64_13.dll` 是 NVIDIA 的二进制运行库，不适用 llama.cpp 的 MIT 许可证。

- 官方条款：https://docs.nvidia.com/cuda/eula/index.html
- 官方条款页面快照：[NVIDIA-CUDA-EULA.html](licenses/NVIDIA-CUDA-EULA.html)，获取日期 2026-12-06。
- CUDA 13.0 版本条款与其附带的第三方声明：[NVIDIA-CUDA-13.0-EULA.html](licenses/NVIDIA-CUDA-13.0-EULA.html)。其可分发组件表列出 CUDA Runtime 和 CUDA BLAS Library；使用随软件提供的 NVIDIA 组件须遵守适用的 NVIDIA 条款，不得将它们视为本项目自行授权的开源代码。

官方条款区分可分发组件与其他 SDK 部分，且有分发条件。当前打包保留的是本机已有运行库；公开发布前应核对这些具体版本的分发资格、原始声明和所需最终用户条款，不能将本文或网页快照视为对全部二进制的许可审计结论。此项不影响本地开发包的生成，公开发布由后续发布工作处理。

## 模型与项目源码

- 本包不包含模型权重。官方模型页：https://huggingface.co/prism-ml/Ternary-Bonsai-2.5-27B-GGUF 。模型使用与分发以具体模型页的许可为准。
- JavaScript/Rust 依赖由 package-lock.json 与 Cargo.lock 锁定，开发包不包含其缓存或完整源码副本。
- 托盘工具自身尚未选定仓库级开源许可证；发布者应确定后添加 LICENSE。不要将上游 MIT 文本冒充为整个项目的许可证。
