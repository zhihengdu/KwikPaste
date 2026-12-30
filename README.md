# KwikPaste Lite

这是 [zhihengdu/KwikPaste](https://github.com/zhihengdu/KwikPaste) 的本地精简版，基于 [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 原生 Rust + GPUI 工作区。当前版本 **2.1.5**，对应标签 `lite-v2.1.5`。安装包见 [2.1.5 发布页](https://github.com/zhihengdu/KwikPaste/releases/tag/lite-v2.1.5)；版本及附件以发布页为准。

## 使用

| 操作 | Windows | macOS |
| --- | --- | --- |
| 打开历史 | `Alt+C` | `⌃⌥C` |
| 偏好设置 | `Alt+X` | `⌥X` |

升级保留自定义快捷键。支持纯文本、代码、HTML、RTF 和图片，提供搜索、收藏、置顶、分组、备注、文本识别及自定义规则。在「收录与清理」中可关闭图片收录、富文本格式或来源应用图标，立即减少后续处理；已有历史保留。新增开关对旧配置默认开启。Lite 不提供同步和本地拓展，也不通过上游更新源自动升级。

**文件复制不再进入历史。** 从 Finder 或资源管理器复制文件、目录、多文件或图片文件时，系统仍可正常粘贴文件；即使附带文本或位图也跳过。复制路径字符串、代码和截图不受影响。升级前请备份：旧文件记录留在原库但不显示，合并导入会跳过这些记录。

## 资源与渲染

偏好设置 → 通用中可切换低资源模式（默认开启）。保留快捷键面板，隐藏时释放列表与缩略图缓存。Windows 默认先尝试硬件，失败回退到 WARP。完全退出后可用 `KwikPaste.exe --renderer=software` 强制软件模式。Windows 真机验收状态及已知限制见下方文档。

- [版本变更与升级](docs/LITE_CHANGES.md)
- [内存实测、限制及复现命令](docs/MEMORY_ANALYSIS.md)
- [Windows 无 GPU 验收](docs/WINDOWS_NO_GPU.md)
- [2.1.5 性能对照与验证范围](docs/PERFORMANCE_2.1.5.md)

| 设备 | 普通安装 | 便携使用 |
| --- | --- | --- |
| Windows x64（Intel / AMD） | `KwikPaste_2.1.5_x64-setup.exe` | `KwikPaste_2.1.5_x64_portable.zip` |
| Windows ARM64 | `KwikPaste_2.1.5_arm64-setup.exe` | `KwikPaste_2.1.5_arm64_portable.zip` |
| Apple Silicon Mac | `KwikPaste_2.1.5_aarch64.dmg` | — |
| Intel Mac | `KwikPaste_2.1.5_x64.dmg` | — |

Windows 安装版运行安装程序；便携版完整解压后运行 `KwikPaste/KwikPaste.exe`。Mac 打开 DMG，将应用拖入「应用程序」。本 Fork 安装包没有上游更新签名或 Apple 公证，系统可能要求确认来源；macOS 更新后可能需重新授权辅助功能。每次下载可核对发布附件 `SHA256SUMS.txt`。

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
