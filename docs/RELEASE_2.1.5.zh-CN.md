## 本次更新

**KwikPaste Lite 2.1.5** 新增 Intel Mac 安装包，改进 Windows 软件渲染，并优化代码粘贴和大图预览。与上一个公开版 2.1.3 相比，有两项使用变化：

- **新安装默认只收录纯文本。** 如需截图、富文本或来源应用图标，请在「偏好设置 → 收录与清理」中分别开启。升级保留已有选择。
- **复制文件不再写入历史。** 从 Finder 或资源管理器复制文件后仍可正常粘贴。以纯文本复制的路径仍会收录；旧文件记录只是隐藏，并未从数据库中删除。

历史搜索、收藏、分组、匹配规则及备份均在本地使用。已移除在线公告、反馈、遥测和自动更新，升级需手动下载安装包。

**升级前请先备份历史记录和设置，完全退出旧版本。** Lite 安装版沿用原应用标识及数据目录，不适合与上游版并行使用。

## 安装包选择

| 适用设备 | 推荐下载 | 便携版 / 应用归档 |
| --- | --- | --- |
| Windows x64（Intel / AMD） | [x64 安装程序](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_x64-setup.exe) | [x64 ZIP](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_x64_portable.zip) |
| Windows ARM64 | [ARM64 安装程序](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_arm64-setup.exe) | [ARM64 ZIP](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_arm64_portable.zip) |
| Apple Silicon Mac（M 系列） | [Apple Silicon DMG](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_aarch64.dmg) | [Apple Silicon 应用归档](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_aarch64.app.tar.gz) |
| Intel Mac | [Intel DMG](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_x64.dmg) | [Intel 应用归档](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/KwikPaste_2.1.5_x64.app.tar.gz) |

Windows 普通用户运行安装程序。便携版完整解压后运行 `KwikPaste/KwikPaste.exe`，保留同目录的 `portable.txt` 和 `data`。Mac 打开 DMG 并拖入「应用程序」。额外的 `.app.tar.gz` 是同架构应用归档，通常选择 DMG 即可。

## 性能优化

- macOS 缩略图优先用 ImageIO 按显示物理尺寸降采样，保留 EXIF 方向、透明度和颜色；原图文件保持完整。系统不支持的格式继续走有限额的 Rust 解码器，Windows 保留 WIC。
- 图片、缩略图路径与分页的等待队列设上限；隐藏面板或替换请求时取消过期任务，解码前再次检查有效性，旧结果不能覆盖新请求。
- 列表、来源图标与大图预览共用 UI 解码许可。隐藏后清理缓存，Windows 闲置 60 秒请求收缩工作集；macOS 在 60 秒及 300 秒尝试归还空闲堆页，不再受调试日志开关影响，保留快捷键、托盘、监听和原生窗口。
- 实际测试环境、测量口径与限制见 [性能记录](https://github.com/zhihengdu/KwikPaste/blob/lite-v2.1.5/docs/PERFORMANCE_2.1.5.md)。内存和延迟目标不代表所有设备均能达到。

## Windows 无 GPU 兼容

默认 auto 模式优先尝试硬件，设备及绘制资源不满足要求时可回退 D3D11 WARP。设备恢复有次数上限，避免无限初始化。WARP 使用低开销显示效果与可见区预加载策略。

如果窗口无法正常显示，可完全退出旧实例，在程序所在目录打开 PowerShell，强制使用软件渲染：

```powershell
.\KwikPaste.exe --renderer=software
```

保留 `--renderer=auto` 和 `--renderer=hardware`。WARP 需要 Windows Direct3D 运行时和可用桌面会话。Basic Display Adapter、无 vGPU 虚拟机、RDP、锁屏与真实驱动重置仍需结合具体设备验证。

## 剪贴板收录优化

「收录与清理」可分别配置：

- 收录图片：关闭后提前跳过新图片读取、哈希和缩略图；仍收录可用文本，保留旧图片历史。
- 保留富文本格式：关闭后优先纯文本，保留缩进、换行和 Unicode。
- 显示来源应用图标：关闭后跳过图标提取、转换与展示，保留来源名称及筛选。

新安装和恢复默认设置时，这三项均关闭。旧版配置保留已有选择；缺少新字段时沿用旧行为。

## 程序员使用体验

列表按摘要展示，正文按需加载；预览内容与尺寸度量合并为一次读取，减少大文本副本。保留完整正文的复制、粘贴、搜索和所有自定义规则，预览截断不修改原文。复用纯文本输入缓冲；纯文本粘贴保留缩进、尾空格和换行，单行制表符分列表格仍去掉末尾 CRLF。

- 保留中文、编号和字母数字短横线组合、代码、JSON、SQL、日志等规则，增加分支、端口、配置、正则特征、相对路径识别。自定义规则可逐条启停。
- 规则测试上限 10 MiB，独立于实际文本收录上限。结构化检测预算 256 KiB，新正则与旧回溯正则预算 1 MiB；不截前缀冒充全文匹配。未决排除规则或敏感规则超限、执行失败时保护性拒收，禁用的规则不执行。

## 问题修复

- 防止取消后的旧图片任务污染同路径的新缓存。
- 修复 macOS 悬停预览抢走主面板键盘焦点，预览显示时仍可继续操作主列表。
- 防止快速滚动、反复打开窗口积累无效后台读取。
- 保留关闭图标前已有的来源图标字段，重新开启后允许补取。
- macOS 后台剪贴板回调使用 autoreleasepool；同系统序号的重复通知提前返回。
- 修复 GitHub 安装包关闭更新器签名时同时跳过 macOS 应用签名的问题，保留 ad-hoc 应用签名与严格校验。

## 升级注意事项

覆盖安装保留数据库、图片、自定义规则与快捷键。合并旧备份时会跳过文件记录；全库恢复会替换当前数据库。便携版迁移时请一并复制 `data` 目录，不要同时运行安装版和便携版。

## 已知限制

本版 Windows 安装包和便携版在 macOS 上交叉编译，尚未在 Windows 实机上安装、运行这批正式包。Windows x64 的一项富文本测试未通过：复制包含临时图片的 HTML 时，图片可能未能嵌入。新安装默认不收录富文本。

Windows 安装包和主程序未使用 Authenticode 签名。macOS 应用使用 ad-hoc 签名，未经 Apple 公证。系统可能提示确认来源，macOS 升级后可能需要重新授予辅助功能权限。本版不使用上游更新签名，也不提供自动更新清单。

未默认启用销毁重建窗口等实验休眠方式。内存中的字体、图形设备与窗口 backing store 仍有固定成本；请查看性能文档中的实测和未验证项目。

## 文件校验

下载同一 Release 的 [SHA256SUMS.txt](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.5/SHA256SUMS.txt)，其中列出了 8 个安装包和归档的 SHA-256。macOS 可在下载目录运行 `shasum -a 256 -c SHA256SUMS.txt`（需下载全部列出的附件）；单文件可运行 `shasum -a 256 文件名`。Windows 用 `Get-FileHash 文件名 -Algorithm SHA256`，与校验文件对应行比较。校验值用于检查下载完整性。
