# KwikPaste Lite

这是 [zhihengdu/KwikPaste](https://github.com/zhihengdu/KwikPaste) 的本地精简版，基于 [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 原生 Rust + GPUI 工作区。当前源码 **2.1.5**，目标标签 `lite-v2.1.5`。请在 [正式发布页](https://github.com/zhihengdu/KwikPaste/releases/latest) 核对实际可用版本和架构；下表是 2.1.5 的文件命名，不代表已发布。 [English](docs/README.en-US.md)

## 使用

| 操作 | Windows | macOS |
| --- | --- | --- |
| 打开历史 | `Alt+C` | `⌃⌥C` |
| 偏好设置 | `Alt+X` | `⌥X` |

升级保留自定义快捷键。支持纯文本、代码、HTML、RTF 和图片，提供搜索、收藏、置顶、分组、备注、文本识别及自定义规则。新安装及重置默认只收纯文本，图片、富文本和来源应用图标可在「收录与清理」中分别开启。旧配置保留原值，缺少新字段按旧行为兼容，不清除已有记录。

**离线使用。** 不包含同步、扩展、OCR、在线翻译、公告、反馈、遥测或自动更新服务。更新通过手动下载并本地安装完成。用户主动打开网址等外部操作不属于后台服务。

**文件复制不再进入历史。** 从 Finder 或资源管理器复制文件、目录、多文件或图片文件时，系统仍可正常粘贴文件；即使附带文本或位图也跳过。路径字符串和代码仍按文本收录；截图等位图需开启图片收录。升级前请备份：旧文件记录留在原库但不显示，合并导入会跳过这些记录。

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

## 本地打包与发布

GitHub Actions 不再构建安装包。Windows 和 macOS 分别运行 `node scripts/release/build-lite.mjs`，各生成两个架构的包到 `dist/lite-v<版本>/`。合并八个包后运行 `node scripts/release/publish-lite.mjs` 校验；仅显式添加 `--draft --sha <构建提交>` 才会上传草稿，公开发布需手动确认。详见[本地发布步骤](docs/LOCAL_RELEASE.md)。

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
