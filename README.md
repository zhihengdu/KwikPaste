# KwikPaste Lite

这是 [zhihengdu/KwikPaste](https://github.com/zhihengdu/KwikPaste) 的本地精简版，基于 [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 原生 Rust + GPUI 工作区。当前开发版本 **2.1.4**，计划标签 `lite-v2.1.4`，不是已发布声明。下载请核对 [Fork 的发布页](https://github.com/zhihengdu/KwikPaste/releases)，不要混装上游版本。

## 使用

| 操作 | Windows | macOS |
| --- | --- | --- |
| 打开历史 | `Alt+C` | `⌃⌥C` |
| 偏好设置 | `Alt+X` | `⌥X` |

升级保留自定义快捷键。支持纯文本、代码、HTML、RTF 和图片，提供搜索、收藏、置顶、分组、备注、文本识别及自定义规则。可在收录设置中关闭图片。Lite 不提供同步和本地拓展，也不通过上游更新源自动升级。

**文件复制不再进入历史。** 从 Finder 或资源管理器复制文件、目录、多文件或图片文件时，系统仍可正常粘贴文件；即使附带文本或位图也跳过。复制路径字符串、代码和截图不受影响。升级前请备份：旧文件记录留在原库但不显示，合并导入会跳过这些记录。

## 资源与渲染

偏好设置 → 通用中可切换低资源模式（默认开启）。保留快捷键面板，隐藏时释放列表与缩略图缓存。Windows 默认先尝试硬件，失败回退到 WARP。完全退出后可用 `KwikPaste.exe --renderer=software` 强制软件模式。Windows 真机验收状态及已知限制见下方文档。

- [版本变更与升级](docs/LITE_CHANGES.md)
- [内存实测、限制及复现命令](docs/MEMORY_ANALYSIS.md)
- [Windows 无 GPU 验收](docs/WINDOWS_NO_GPU.md)

## 原生开发

```sh
cargo run --locked -p kwikpaste-app
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --release -p kwikpaste-app
```

仅面向 macOS 与 Windows。Windows 便携包应保留 `KwikPaste.exe` 旁的 `portable.txt`，迁移时一并复制 `data`。不要同时运行安装版与便携版。`src/` 和 `src-tauri/` 是旧版实现，非本轮构建入口。

[开发约定](AGENTS.md) · [反馈问题](https://github.com/zhihengdu/KwikPaste/issues) · [Apache-2.0 许可证](LICENSE)

快贴 1.x 基于 Apache-2.0 许可的 [EcoPaste](https://github.com/EcoPasteHub/EcoPaste) 二次开发，2.0 起使用 Rust 原生重写。
