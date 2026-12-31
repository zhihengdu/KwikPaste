# KwikPaste AI 项目上下文

## 1. 当前项目摘要

**KwikPaste Lite 源码 2.1.5，尚未发布。** 2026-12-31 写入前 `main` = `origin/main` = `40e059d`。唯一正式发布是 [lite-v2.1.3](https://github.com/zhihengdu/KwikPaste/releases/tag/lite-v2.1.3)；[README](../README.md) 和 [2.1.5 发布稿](RELEASE_2.1.5.zh-CN.md) 里的目标链接不能用作发布证明。先读 [AGENTS.md](../AGENTS.md)，再按 [§17 索引](#17-关键源码阅读索引) 选文件。本文是有日期的证据快照，不覆盖仓库规则。

| 快速判断 | 结论与下一步入口 |
| --- | --- |
| 产品与首要目标 | 本地常驻剪贴板管理器；Apple Silicon、Windows x64（可能完全无硬件 GPU）。代码、用户编号、普通文本和必要图片优先。低内存、低后台 CPU、唤起快、粘贴不抢焦点。 |
| 已有能力 | Rust + GPUI；自定义规则逐条启停。已裁同步和扩展；2.1.4 起去文件历史、默认低资源、增加 WARP；2.1.5 做了 ImageIO、解码限流、过期读取取消、合并预览和轻量收录开关。**不能把这些全部归给 2.1.3 安装包**。 |
| 开发与改动 | 重点为 2.1.5 验证和发布收尾；上个 Tag 后 6 个提交均已推送。未推送、暂存、未暂存、未跟踪均为 0，无本地在制业务补丁。见 §6–10。 |
| 主要阻塞 | [Native CI 52721586695](https://github.com/zhihengdu/KwikPaste/actions/runs/52721586695) 失败：macOS 未获 runner，Windows 检查及双架构编译通过，冒烟、大小检查跳过。旧 SHA 另有 1 次排队。无 2.1.5 Release 运行。见 §15。 |
| 易误读的实测 | 正常 macOS release 的两次显式堆回收被 Debug 日志级别挡住，自测走另一套日志；隐藏 120/300 s 的 32.1 MiB 是阶段自测。Windows WARP 有代码及测试定义，尚缺本 Fork 运行通过及真机证据。见 §11–13。 |
| 优先五项 | ① 解开 CI 对 macOS 容量的依赖并完成同 SHA 验证；② 修正 macOS 回收调用并复测；③ 验收无 GPU Windows 和设备恢复；④ 明确大文本规则的跳过边界；⑤ 核完正式包、校验和与下载入口。详见 §16。 |
| 首读文件 | 启动 `crates/kwikpaste-app/src/main.rs`，收录 `crates/kwikpaste-core/src/clipboard/watcher.rs`，规则 `crates/kwikpaste-core/src/clipboard/rules.rs`，闲置 `crates/kwikpaste-app/src/platform/trim.rs`，CI `.github/workflows/native-ci.yml`。 |
| 不重复试错 | 大 WebP 全切 ImageIO 峰值更高；盲降 SQLite 缓存未见稳定收益；Tauri CLI 全局 `--no-sign` 误伤应用签名。销毁重建窗口尚无净收益对照。见 §14。 |
| 不能破坏 | 仅 macOS / Windows，原生 2.x 不引入 WebView；保留非激活面板、WARP、已发布 migration 校验和与安装契约。勿读真实剪贴板或用户库做自测；仅向 Fork 推送。见 §19。 |

## 2. 审计时间与版本基准

| 项目 | 审计值 | 复核依据 |
| --- | --- | --- |
| 快照 | 2026-12-31 09:16:52 +08:00 开始；本次文档及索引写入前 | 本地日期为上海时间；Actions 和 Release 表用 UTC。文档提交一定晚于此 SHA，不要递归修改基准。 |
| Fork | [zhihengdu/KwikPaste](https://github.com/zhihengdu/KwikPaste)，公开；唯一配置的 remote 为 `origin` | `git remote -v`、`gh api repos/zhihengdu/KwikPaste`；默认分支 `main`。 |
| 当前分支、本地 HEAD、远端默认 HEAD | `main` 跟踪 `origin/main`，二者均为 [`40e059d4ddab57d41c6ddf37bb60f08e6c116891`](https://github.com/zhihengdu/KwikPaste/commit/40e059d4ddab57d41c6ddf37bb60f08e6c116891) | `git fetch origin --tags` 后 `git branch -vv`、`git ls-remote --symref origin HEAD`、`git rev-list --left-right --count HEAD...origin/main` = `0 0`。 |
| 原始上游 | [ManSanDADADA/KwikPaste](https://github.com/ManSanDADADA/KwikPaste)，parent 和 source 相同；`main` = `c694a9700c24fb21e1f0bb3973ecb4c8feab86ce` | 无 `upstream` remote；只读获取上游 main，不取它的标签。GitHub compare 与本地 `merge-base` / `rev-list` 一致，未合并。 |
| 分叉 | 共同基点 `f86f3bba5f0a9ffb83abf9def170f42d07e70b96`；Fork 独有 9，上游独有 5 | `git rev-list --left-right --count 40e059d...c694a97`。此处与比较 `origin/main` 的 0/0 不同。 |
| 版本 | [Cargo.toml](../Cargo.toml) workspace 与 [Cargo.lock](../Cargo.lock) 六个成员均为 **2.1.5**；目标 `lite-v2.1.5` | `git tag --sort=-version:refname` 与远端仅 `lite-v2.1.3`，带注释 Tag 对象 `9949fd4`，解引用到 `fc90167`；无 2.1.4 / 2.1.5 Tag，无更高 Lite 目标证据。 |
| 范围 | 非浅克隆，HEAD 可达 728 个提交；浏览近 30 条标题、近 15 条文件统计，逐笔分析全部 9 个 Fork 提交 | `git log -30 --oneline`、`git log -15 --stat`、`git show`、区间 diff。只对关键上游演变取样，未逐笔审查全部上游历史。 |

## 3. 用户需求与设备约束

需求来自本次审计委托；“已实现”指当前源码存在，验证强度另见 §12、§13、§15。许可证 [Apache-2.0](../LICENSE)。

| 明确需求 | 已实现 | 差距、待验证或边界 |
| --- | --- | --- |
| Apple Silicon；Windows x64，可无 GPU | 原生 arm64 Mac、Windows x64；兼建 Intel Mac、Windows ARM64。Metal / D3D11，Windows 自动或强制 WARP。 | Apple M2 有隔离回归；无 GPU 安装和长期运行仍需验证。旧 Release 缺 Intel Mac，不能拿旧包验收新 WARP。 |
| 常驻轻量、稳定、快响应 | 默认低资源、延迟首查、隐藏清缓存、分段闲置、按需绘制、看门狗。 | MAC-001、PERF-001/002；自测关闭真实监听，不能证明生产后台 CPU 或长期稳定性。 |
| 复制代码、编号、普通文本；自定义匹配及逐条开关 | 25 个内置检测项、字面量/正则、独立 `enabled`、测试输入、保存和重启回归。 | 编号不是任意 Unicode 子串；规则大小预算与收录上限不同，见 RULE-001。 |
| 不要同步、扩展、文件历史 | 原生工作区删除服务和扩展打包；文件格式否决本次收录。 | 兼容字段、历史库行、旧备份、许可证和 1.x 源码仍在；未承诺数据擦除或完全断网。 |
| 保留必要图片、文本历史 | 文本/图片、检索、置顶、收藏、分组、备注、复制粘贴、备份；图片、富文本与来源图标可分别关。 | 默认三项开；路径字符串可收录。复制图片文件与复制位图不同，见 §5。 |
| 用 `gh` 管理 Actions / Release，保留兼容能力 | Fork 专用发布守卫和校验流程已提交；CLI 已能读取运行与附件。 | 仅手动下载升级，待同 SHA CI、四架构产物与验收。无自动升级源；不为跑绿跳过 WARP。 |

## 4. 项目架构与核心模块

[工具链](../rust-toolchain.toml) Rust 1.96.0，minimal + rustfmt/clippy；resolver 3，edition 2024（Core 保留 2021）。根 workspace `crates/*`，二进制 `KwikPaste`。锁定 `gpui-pre*` 0.3.7、`gpui-base`/`gpui-component` 0.7.0；`[patch.crates-io]` 指向五份本地副本，不能只看版本号。release 使用 LTO、单 codegen unit、`opt-level="z"`、strip、`panic="abort"`，图形/图像等热点包另设优化级别。1.x 的 React/Tauri（`src/`、`src-tauri/`）仅修 bug，独立锁文件和 target；原生发布仍借用 Tauri 打包工具。

**路径约定**：下表及后文 `A/` = [`crates/kwikpaste-app/src/`](../crates/kwikpaste-app/src/)，`C/` = [`crates/kwikpaste-core/src/`](../crates/kwikpaste-core/src/)，`O/` = [`crates/kwikpaste-os/src/`](../crates/kwikpaste-os/src/)，`U/` = [`crates/kwikpaste-ui/src/`](../crates/kwikpaste-ui/src/)，`S/` = [`crates/kwikpaste-setup/src/`](../crates/kwikpaste-setup/src/)，`R/` = [`crates/kwikpaste-updater/src/`](../crates/kwikpaste-updater/src/)，`G/` = [`third_party/gpui/`](../third_party/gpui/)。其余代码路径相对仓库根，§17 给可点击入口。

```mermaid
flowchart LR
  OS[系统剪贴板] --> W[Watcher 线程] --> I[读取和规则] --> P[串行去重写入]
  I --> D[原图与磁盘缩略图]
  P --> DB[(SQLite + FTS5)]
  P --> E[CoreEvent] --> L[GPUI 列表]
  H[热键 / 托盘 / 第二实例] --> M[PanelCommand] --> L
  L --> Q[CoreSource 分页 / 预览] --> DB
  Q --> D
  L --> T[写回保护和粘贴] --> OS
```

| 模块 | 职责 | 关键文件 | 函数 / 类型 | 依赖 | 实现状态与关注点 |
| --- | --- | --- | --- | --- | --- |
| 启动与单实例 | 安装/辅助入口先分流，初始化健康管理；主实例先建 Core 再建 GPUI，第二实例转交请求 | `A/main.rs`、`A/platform/mod.rs`、`A/core_host.rs` | `main` → `launch` → `core_host::start` → `configure_renderer`（Win）→ `create` → `Application::run` → `platform::start` → `clipboard::attach` | `O/single_instance.rs`、`A/identity.rs` | 已实现；正式身份和开发身份不同。面板默认隐藏，`QuitMode::Explicit`。 |
| 生命周期 | 服务注入、设置/DB/清理启动、退出关停和崩溃降级 | `C/root.rs`、`C/runtime.rs`、`A/platform/settings.rs`、`A/health/mod.rs` | `CoreHost`、`Core::start` / `shutdown`、`serve`、`clean_exit` | `CoreRuntime`、`NativeServices`、`CoreEvent` channel | Tokio 2 worker、最多 4 blocking，不是进程总线程数。崩溃降级可停监听；正常退出需清理看门狗标记。 |
| 监听 | 监听变化、稳态等待、重试、来源过滤、回环抑制 | `C/clipboard/watcher.rs`、`C/clipboard/guard.rs` | `start_watcher` → `spawn` → `ClipboardChangeHandler::handle_change` → `capture_change`、`RepeatFilter`、`WritebackGuard` | `clipboard-rs` 0.3.5、OS 序号、独立线程 | 同序号早退；macOS `changeCount` 轮询 120 ms、稳定等待 40 ms；Windows `WM_CLIPBOARDUPDATE`、等待 150 ms。最多 6 轮稳定检查；读错再按 7 档延时重试。 |
| 文本/图片收录 | 选择格式，检查字节、敏感/忽略规则，构造条目及来源 | `C/clipboard/read.rs`、`C/clipboard/ingest.rs`、`C/clipboard/apps_registry.rs` | `ClipboardReader::read_with_capture` → `build_item_with_settings` → `capture_source` | `ClipboardBackend`、`CompiledRules`、`ImageStore` | 纯文本保留缩进换行，富文本以系统纯文本检索；来源缓存 1024。1 s 内连续同哈希可被 RepeatFilter 合并，不能推断每次复制都写库。 |
| 规则 | 合并内置与用户覆盖、校验、编译、匹配、测试 | `C/clipboard/rules.rs`、`C/clipboard/rules/detect.rs`、`A/preferences/view/custom_rules.rs` | `effective_rules`、`RuleCache`、`CompiledRules`、`RuleEditor::run_test` | `regex`、`fancy-regex` 兼容旧模式、设置快照 | 已实现；预算、优先级及禁用语义见 §5。 |
| 持久化与变更通知 | 来源 upsert、串行去重、通知清理及 UI | `C/clipboard/persist.rs`、`C/db/items.rs`、`C/events.rs` | `persist_and_notify` → `store` → `upsert_item` → `ClipboardUpserted` | BLAKE3、`upsert_lock`、池、`A/platform/settings.rs` | 先拿锁再取池，换库不会写旧连接；来源失败可降级。轻量 UI 读取可取消，写入独立完成。 |
| 数据库 | 打开 `db/clipboard.db`、校验迁移、共享连接 | `C/db/init.rs`、`C/db/path.rs`、`C/env.rs`、`C/db/state.rs` | `init`、`adopt_published_checksums`、`CoreOptions` | sqlx 0.9.0、SQLite、[12 个迁移](../crates/kwikpaste-core/migrations/) | 默认上限 3，WAL + Normal、外键、增量 auto-vacuum（旧库生效有条件），不覆盖既有校验和。 |
| 搜索与分页 SQL | 摘要投影、来源 LEFT JOIN、过滤、排序 | `C/db/items.rs`、`crates/kwikpaste-core/migrations/0001_init.sql`、`crates/kwikpaste-core/migrations/0002_fts_update_trigger.sql` | `query_items_page`、`LIST_SELECT_ITEM`、`KeywordFilter::from_keyword`、`push_list_query` | FTS5 trigram，触发器跟踪 `search_text` / `note` | 所有空白分词均 ≥3 字符才走 MATCH；有短词整串转义 LIKE；空白不筛。offset ≥300 先取 rowid 再回表重排；首页不足一页时省 COUNT。 |
| 列表与失效 | GPUI 虚拟列表、稀疏页、淘汰及读取取消 | `A/clipboard/view/list.rs`、`A/clipboard/model/list_model.rs`、`A/clipboard/source/core_source.rs` | `ClipboardList::fetch` / `on_panel_event`、`ListModel::load_range` / `release_rows`、`CoreSource::list` | `Core::list_items`、`runtime::read_task` | 每页 30，常规前后预载 30 行，WARP 仅可见区；缓存 >180 行按半径 90 裁剪。最多 1 次替换 + 2 个合并页。 |
| 正文与预览 | 正文按需读，合并预览内容与尺寸度量 | `C/root.rs`、`C/presenter/preview.rs`、`A/clipboard/view/list/previewing.rs` | `CoreSource::preview` → `preview_with_metrics`、`build_preview_payload` | 条目查询、文本呈现、GPUI 定时器 | 减少一次完整读取；保留脱敏、原文复制与检索。没有证明小文本都更快。 |
| 原图与缩略图 | 原图按哈希分片；首次需要时生成最长边 300 的 PNG | `C/clipboard/storage.rs`、`C/imaging.rs`、`C/imaging/image_io.rs` | `ImageStore::store` / `ensure_thumbnail_async`、`encode_thumbnail`、`disk_thumbnail` | Tokio `Semaphore(1)`、`spawn_blocking`、ImageIO / Rust | 文件存在即复用；许可移入阻塞任务。单边上限 16384、分配检查 256 MiB，均非进程峰值保证。 |
| UI 位图 | 缩略图、来源图标、大图预览共享解码许可 | `A/clipboard/view/image_cache.rs`、`A/clipboard/view/viewer.rs`、`O/win/imaging.rs` | `KpImageCache::request` / `finish`、`DECODER`、`decode_pixels`、`ImageViewer::decode` | macOS JPEG/PNG 优先 ImageIO；Windows 非 WebP/ICO 走 WIC；其余受限 Rust | 缩略图软预算低/标准 2/8 MiB，当前帧可超；每缓存最多 8 个 pending，路径任务另限 8。弱票据校验同 key 新旧结果。 |
| 热键与托盘 | 注册、暂停、变更、点击分发 | `A/platform/hotkey.rs`、`A/platform/tray.rs`、`A/platform/instance.rs` | `register` / `apply`、`tray::create`、`instance::serve` | `global-hotkey`、`tray-icon`、`O/win/win_v.rs` | 发行默认历史 Windows `Alt+C` / Mac `⌃⌥C`；偏好 `Alt+X` / `⌥X`。开发热键另设，勿覆盖用户自定义。 |
| 非激活窗口与粘贴 | 串行开合、定位、原应用焦点和按键注入 | `A/platform/panel.rs`、`A/platform/paste.rs`、`A/platform/native_windows.rs`、`A/platform/native_macos.rs` | `PanelCommand` → `run` → `show` / `hide`、`paste`、`paste_selection` | `U/lib.rs::open_window`、`O/win/panel.rs`、`O/mac/panel.rs`、`O/keystroke.rs` | 两端 `show_without_activating`；编辑态另处理。UI 主题从 `U/theme/` 取值。隐藏保留原生窗口。 |
| 图形与恢复 | macOS Metal，Windows D3D11 / WARP | `G/gpui-pre-apple/src/metal_renderer.rs`、`G/gpui-pre-windows/src/directx_devices.rs`、`A/platform/watchdog.rs` | `MetalRenderer`、`get_adapter`、`render_ok` | `O/mac/metal.rs`、GPUI 补丁 | Metal 初始图集 512；Windows 选择和恢复见 §13。设备异常可能有序重启。 |
| 配置与清理 | 读写 `settings.json`、校验 patch、定时与插入触发保留策略 | `C/settings/store.rs`、`C/settings/model.rs`、`C/clipboard/cleanup.rs`、`C/db/retention.rs` | `Core::update_settings`、`SettingsStore::update` / `commit_update`、`write_atomic`、`CleanupScheduler` | `SettingsUpdated` → `A/platform/settings.rs::follow` | 对象深合并，数组整替；坏配置保护、规则回滚。清理 tick 60 s、请求防抖 1.5 s，区别于 UI 闲置。 |
| 隐藏与闲置 | 取消预览和读取、清位图、安排唯一闲置任务 | `A/platform/trim.rs`、`A/clipboard/view/list.rs`、`O/mac/mod.rs`、`O/win/mod.rs` | `IdleTrim`、`schedule`、`any_visible` | `PanelEvent`、窗口关闭订阅 | 显示时取消，60 s 再检查可见性；Win 请求收缩工作集，Mac 设计上 60/300 s 归还空闲堆页，实际受 MAC-001 限制。 |
| 安装 / 备份 / 更新 | 安装外壳、迁移和恢复、更新 UI 与签名验证 | `S/bin/pack.rs`、`S/stub/mod.rs`、`A/setup/mod.rs`、`A/setup_mac.rs`、`C/backup.rs`、`R/lib.rs` | `stub::run`、`run_if_requested`、`merge_items`、`overwrite_import`、`Updater::start` | `S/install.rs`、`R/channel.rs`、`R/verify.rs` | Windows setup / portable；Mac DMG / app 归档。生产端点空，保留验证和测试交接。 |
| 构建发布 | 编译检查、冒烟、装包、草稿 | `.github/workflows/native-ci.yml`、`.github/workflows/native-release.yml` | `check`、`build`、`smoke`、`install-test`、`publish-lite` | `scripts/release/package-native.mjs`、`scripts/release/publish-lite.mjs`、`gh` | 已定义，未在本 Fork 完整跑通。CI 开发身份构建和正式包有区别。 |

## 5. 已实现功能及精简范围

| 边界 | 当前代码行为 | 证据 / 容易误判之处 |
| --- | --- | --- |
| 规则配置 | `clipboard.customRules` 存自定义和被改过的内置项。最多 100 条自定义，模式串 ≤500 字符；新建默认 `Regex`、优先级 100，旧配置缺 mode 用 `LegacyRegex`。支持 Exact / Contains / Prefix / Suffix / Detect。 | `C/clipboard/rules.rs::check_ids` / `compile_pattern`、`C/settings/store.rs::prepare_rules`。新正则用 `regex`；旧模式才允许回退到有回溯限制的 `fancy-regex`。禁用仍校验身份、字段与总量，不编译、不执行；重新启用要通过校验。 |
| 决策和编号 | 内置默认 Include，优先级从 1000 起，Text 兜底排最后；按优先级升序稳定排序。Include/Ignore 首命中竞争，Sensitive/Snippet 独立；无 Ignore 时收录排除判断可直接返回。UUID、JSON、SQL、代码、日志等是文本检测，非 OCR。 | `CompiledRules::build` / `matches` / `spans`；`C/clipboard/rules/detect.rs::user_id` 按整段 ASCII，默认 3–128 字节、至少一个字母和数字，内部可有单个连字符，`dash=true` 表示必须有。纯数字另有 Digits。无命中并不等于拒收。 |
| 设置与预算 | `render_custom_rules` 每条一个 Switch，按 ID 写回；`test_rule` 模拟匹配、首命中和是否收录。默认文本 4 MiB、图片 100 MiB，设 0 不限收录大小。 | 非 Text 检测及测试输入上限 256 KiB；新正则除 Sensitive 外对 >1 MiB 返回不匹配，不截前缀；字面量、旧正则不受此条限制。修改规则不全库重扫。见 RULE-001。 |
| 轻量收录 | `image`、`keepRichText`、`showSourceIcons` 默认 true；关图保留可用文本，关富文本跳过 HTML/RTF，关图标仍有名称和筛选。 | `C/clipboard/read.rs`、`C/db/apps.rs`、`A/preferences/schema.rs`。关闭不抹旧图片或图标。`skipMarked` 默认开；`collectSecrets`、`redactSecrets` 默认均开，标敏/展示脱敏不能当作禁止存储或库加密。 |
| 删除文件历史 | Files 格式先否决，附带文字、图片也跳过；仅路径文本及截图仍可收。无文件卡片/分组/失效扫描；保留图片作为文件粘贴/拖出、定位路径文本和应用图标。 | `C/clipboard/read.rs`、`C/ops/items.rs::prepare_paste_image_as_file`、`C/db/items.rs`、`C/db/retention.rs`、`C/backup.rs`。旧行不展示，常规清空/保留策略跳过；合并导入跳过并计数，覆盖恢复可保留。 |
| 删除服务 | 移除原生同步、扩展宿主与分发、OCR、截图扩展、翻译、WeType 相关实现。Lite 无生产更新清单或用量上报地址；生产模式默认 `offlineMode=false`，仍可拉公告，反馈有独立入口。 | `R/lib.rs::start`、`R/channel.rs`、`R/usage.rs`、`R/announcement.rs::sources`。`extensions/ppocr/licenses/` 留三份声明，`S/uninstall.rs` 清旧目录；`0005/0006/0012` 等历史迁移、旧字段仍在，不构成同步运行证据。 |

## 6. 历史版本与已提交修改

### 6.1 比较基准

| 区间（左端不含） | 提交数 | 净 diff：文件 / 新增行 / 删除行 | 解释 |
| --- | ---: | --- | --- |
| `c7ceafa..f86f3bb` | 11 | 134 / 31829 / 1117 | 上游 2.1.3 版本提交之后至分叉点，仅界定继承边界。 |
| `f86f3bb..fc90167` | 3 | 285 / 2265 / 60455 | Lite 2.1.3 正式 Tag。 |
| `fc90167..ca582cf` | 1 | 109 / 1867 / 4094 | 2.1.4 用 workspace 变更定位，无 Tag。 |
| `ca582cf..40e059d` | 5 | 63 / 2326 / 372 | 2.1.5 开发、验证与打包修正。 |
| `fc90167..40e059d` | 6 | 138 / 4124 / 4397 | 已推送、尚未发布的全部变更。 |
| `f86f3bb..40e059d` | 9 | 364 / 6251 / 64714 | Fork 总净差；统计含文档、锁、补丁与删除文件，不能逐行相加。 |

上游 2.1.3 的 `60e438a` 将 Win+V 占位键注入移出慢钩子回调，`c7ceafa` 更新版本与日志；随后 `cb70b12` 调整钩子顺序。`ea45d8b` 已优化历史查询/渲染，`f86f3bb` 已包含 Mac 监听等待和卸载等。上游之后独有的 5 条中，`f51ce75` 涉及开机启动子进程（MAC-002）、`c694a97` 涉及 GPUI 中文标点；另有扩展、文档和 `9510332` 上游 2.2.0。均未并入，不能当作 Lite 版本路线。

### 6.2 Fork 逐提交账本

日期均为 2026 年，按 +08:00；短 SHA 可用 `git show --stat <SHA>` 展开完整路径、`git diff <SHA>^ <SHA> -- <路径>` 核对逻辑。下列为实际改动的关键文件；删除路径指父提交。验证若引用后续构建，只能证明截至该构建的覆盖。

| SHA · 日期 · 版本（改动文件数） | 原提交标题 | 目的、实际改动及影响 | 测试依据与剩余风险 |
| --- | --- | --- | --- |
| `c863f6f` · 12-29 · 2.1.3（5） | refactor(setup): drop local extension bundling from Windows packages | `S/bin/pack.rs`、`S/payload.rs`、`S/plan.rs`、`scripts/package-portable.ps1`、`scripts/release/package-native.mjs` 去本地扩展参数与装包输入，调整载荷和 Windows 路径夹具。不改安装器命令契约。 | 组合版本 §15 的 Windows 双包构建成功；旧安装残留与覆盖安装须另测，无独立体积差分。 |
| `16b5efd` · 12-29 · 2.1.3（275） | feat(lite): streamline native clipboard workflows and expand rule matching and testing | 删除 `C/sync/`、`C/extensions/`、`C/ocr/`、`C/translate/`、`crates/kwikpaste-ext-*`、`.github/workflows/extension-release.yml` 等；根依赖去 mDNS、配对及截屏相关直接项。`R/channel.rs`、`R/lib.rs`、`R/usage.rs` 隔离在线更新/统计。`C/clipboard/rules.rs`、`C/clipboard/rules/detect.rs`、`A/preferences/view/custom_rules.rs` 增检测、字面量、优先级、编辑测试与缓存，规则上限 50→100。 | 新增 `C/clipboard/rules/lite_tests.rs`、`C/bench.rs`，后续 Win Check 覆盖。减少常驻服务，无可归因进程降幅。保留旧模式和配置，注意 RULE-001。 |
| `fc90167` · 12-29 · 2.1.3（5） | build(macos): remove LAN declarations and validate the Lite bundle contract | `crates/kwikpaste-app/Info.plist`、`packaging/macos/info-plist.json` 去 Bonjour 和局域网说明；`scripts/ci/check-release-config.mjs`、`scripts/ci/check-native-artifacts.mjs` 校验其余契约，`O/mac/drag_out.rs` 补安全前提。 | Tag 对应本次提交；旧运行未完成全矩阵，附件见 §15。移除声明不等于零网络。 |
| `ca582cf` · 12-30 · 2.1.4（109） | feat(lite): drop file history, reduce idle resources and add Windows WARP fallback for 2.1.4 | `C/clipboard/read.rs` / `C/clipboard/payload.rs`、`C/db/items.rs` / `C/db/retention.rs`、`C/backup.rs`、`A/clipboard/model/item.rs` 移除文件载荷与展示。`C/clipboard/rules.rs` 禁用项跳过编译。`A/clipboard/view/list.rs` / `A/clipboard/view/image_cache.rs`、`A/platform/trim.rs`、`A/preferences/view.rs` 做首查延迟、缓存预算和订阅释放；`G/patches/` 引入 Metal 0002、Windows 0017/18。 | Win Check 与两架构编译通过，`C/backup/tests.rs`、规则及隐藏测试；内存是阶段对照。旧文件未擦除，WARP 冒烟被跳过。 |
| `e62dfd2` · 12-30 · 2.1.5（40） | perf(lite): optimize memory usage and CPU overhead for 2.1.5 | `C/imaging/image_io.rs`、`C/clipboard/storage.rs`、`A/clipboard/view/image_cache.rs` / `A/clipboard/view/viewer.rs`：降采样、票据和串行解码。`C/runtime.rs`、`C/root.rs`、`A/clipboard/view/list.rs`：取消读、合并预览、限制排队；`A/platform/trim.rs` 30→60 s、Mac 300 s；`C/settings/model.rs`、`C/clipboard/watcher.rs`：富文本/图标开关、同序号早退。含悬停焦点修复与 Windows 补丁 0019。 | [本地报告](PERFORMANCE_2.1.5.md) App 211、Core 470（5 忽略）、面板 90/90，clippy 和 release 通过。JPEG 改善、PNG 有代价，窗口循环仍需复测；Windows lint 见下。 |
| `f845efd` · 12-30 · 2.1.5（8） | ci(lite): validate WARP and prepare isolated GitHub releases | `.github/workflows/native-ci.yml` / `native-release.yml`、两份 channel-pointer 工作流、`scripts/ci/check-release-guards.mjs`、`scripts/release/publish-lite.mjs` 和 `tools/platform-probes/` 的 device-loss、vsync-idle：增加 WARP 探针、同 SHA 门禁、GitHub 草稿和上游渠道隔离。 | 后续 Windows Check 通过；冒烟、完整打包及草稿路径未贯通，不代表已发版。 |
| `5a93626` · 12-30 · 2.1.5（14） | docs(lite): record 2.1.5 performance measurements and upgrade guidance | `README.md`、`docs/CHANGELOG.zh-CN.md`、`docs/perf/2.1.5/`、`scripts/perf/` 等，保存对照、复现和升级说明。未改应用运行时。 | 本 SHA 触发的 CI 暴露此前的 Win lint，非文案导致；发布链接超前。 |
| `323fa0a` · 12-30 · 2.1.5（1） | fix(ci): restrict deep idle heap collection to macOS | 仅 `A/platform/trim.rs`，整段深闲置等待及检查用 macOS cfg，消除 Windows `needless_return`，Windows 仅保留 60 s。 | 该 SHA 历史 Windows Check、后续 `40e059d` Check 均成功；未解决 MAC-001。 |
| `40e059d` · 12-30 · 2.1.5（3） | fix(release): preserve macOS app signing in GitHub-only packages | `scripts/release/package-native.mjs` 把脚本 `--no-sign` 转成禁用 updater 产物，不再向 Tauri 透传全禁签；严格验证 `.app` 后再 tar。另改 `docs/PERFORMANCE_2.1.5.md` 和 `docs/RELEASE_2.1.5.zh-CN.md`。 | 报告记载本地正式身份 Apple Silicon 签名、内容及 DMG 校验；非 Apple 公证。尚无此 SHA 双 Mac CI 包，见 CI-002。 |

## 7. 已提交但未推送的修改

**0 个。** `origin/main..HEAD` 为空，反向也为空。§6 的 6 个未发布提交已在远端。§7–10 固定为写入本文和 AGENTS 索引**之前**的本工作树快照，下一次审计需重新采样。

## 8. 暂存区修改

**0 个文件。** `git diff --cached --stat`、`--name-status` 和 `git diff --cached` 均空，HEAD 与索引一致。无业务修改可评估完成度、测试、风险或提交条件；也无同一路径横跨两层的差异。

## 9. 工作区未暂存修改

**0 个文件。** `git diff --stat`、`--name-status`、`git diff` 均空。相对索引修改 0、删除 0，无可识别的临时修复、实验、调试、测试或未完成文档。已入库的探针和 CSV 不计为本地修改。

## 10. 未跟踪文件与开发进度

`git ls-files --others --exclude-standard` **0 项**，目标文档此前不存在。忽略的构建目录不在该口径内；另有指向 `ca582cf` 的 detached 基线 worktree，未将其内容合入本快照。当前有证据的在途事项是 §15 的旧 CI 排队和 2.1.5 发版前验证，不能从干净工作树推断其他开发者的进度。

## 11. 当前问题清单

**16 项开放记录：9 `confirmed`，7 待验证（6 `suspected` + 1 `fixed-unverified`）；P0 1 / P1 6 / P2 8 / P3 1。** 计数按 ID，不重复计历史已完成项。P0 核心/数据/发布阻塞，P1 主要体验与资源，P2 有价值的局部问题，P3 低收益维护。`confirmed` 只确认表中窄结论，含已知设计限制；不代表已发生用户故障。成本与实施条件见 §16。

来源：§6 diff、当前源码与 tests、§12 报告及 CSV、§15 Job 日志和注解。`gh api` 查询本 Fork 全状态 issues 返回空；在原生 crates、脚本、平台探针和工作流中检索 TODO/FIXME/HACK 未发现可直接立项的标注。无真实剪贴板、用户库或个人调试日志作为证据。

| ID · 模块 / 问题 | 优先级 | 状态 | 表现、原因与影响 | 证据 / 提交 | 建议及验收条件 |
| --- | --- | --- | --- | --- | --- |
| CI-001 · 四架构门禁 | P0 | confirmed | macOS 托管 runner 多次未接单，`needs: build` 连带跳过 Windows 冒烟和 installer-size；此 SHA 无通过的 Native CI，阻断正式流程。 | `40e059d`、`f845efd`；`.github/workflows/native-ci.yml`，§15 注解 | 先恢复可运行环境，评估按架构拆下游任务；同一候选 SHA 全部 job 成功且探针可查，保留发布总门禁。 |
| RELEASE-001 · 下载入口超前 | P1 | confirmed | README/发布稿指向尚不存在的 2.1.5；Latest 是 2.1.3 且无 Intel Mac，用户可能找不到包或误判功能。 | `5a93626`、`README.md`、`docs/RELEASE_2.1.5.zh-CN.md`、§15 | 区分目标与 Latest；公开前核准现有链接，发版后 Tag 解引用、8 包、校验和、文案和实际下载一致。 |
| MAC-001 · 正常 release 跳过堆回收 | P1 | confirmed | `release_free_heap()` 仅作为两处 `log::debug!` 的参数，正常 Info 下不求值，60/300 s 任务不会主动调用该 API。缓存清理仍执行，不能推断实际损失多少 MiB。 | `6877fc2`、`e62dfd2`、`323fa0a`；`A/platform/trim.rs`、`A/health/logger.rs`、`A/selftest.rs`、`O/mac/mod.rs`；下方验证 | 先执行再记录数值。Info/Debug 同样触发；期间唤起应取消、可见时跳过；分别量回收字节、Footprint 和首帧。 |
| WIN-001 · 无 GPU 安装/恢复风险 | P1 | suspected | 有 WARP 与有限重试，缺系统组合实测；驱动、桌面或高 DPI 切换能否稳定恢复未知，未确认黑屏。 | `ca582cf`、`e62dfd2`、`G/gpui-pre-windows/src/platform.rs`、`A/intro/install.rs`、§13 | 先在 x64 走自动与强制软件，验安装、绘制、搜索、粘贴、锁屏恢复；故障注入后能出帧或有界退出重启，不忙循环。 |
| WIN-002 · 后端日志被过滤 | P2 | confirmed | GPUI 的 `renderer=…` 为外部 crate 的 Info；应用文件日志和自测 stderr 对非 KwikPaste target 仅收 Warn 及以上。不能只按文档找该行判断后端。 | `ca582cf`；`G/gpui-pre-windows/src/directx_devices.rs`、`A/health/logger.rs::enabled`、`A/selftest.rs` 的 `StderrLogger::enabled` | 应用层在初始化及恢复后报告实际模式；普通及自测日志可区分请求/实际模式，且与 `software_renderer()` 一致。 |
| PERF-001 · 窗口循环后驻留 | P1 | suspected | 阶段版空库 100 次后 RSS 404.469 MiB，设置 20 次后独立样本 Footprint 高于基线；采样边界/窗口资源/分配器有待拆分，未证实泄漏。 | `ca582cf`、`e62dfd2`；`A/preferences/view.rs`、`A/clipboard/view/viewer.rs`、`A/platform/trim.rs`、§12 | 解锁桌面多轮同条件，追踪窗口、订阅、图集和缓存。关闭后数目回归，65/305 s 及 1 h 无持续增长，报告异常样本。 |
| PERF-002 · 后台 CPU 和唤醒 | P1 | suspected | macOS 120 ms 轮询、10 s 渲染健康检查、60 s 清理 tick 仍在；自测禁用真实监听，生产唤醒及 WARP CPU 缺证据，尚不能判为过高。 | `f86f3bb`、`e62dfd2`；`C/clipboard/watcher.rs`、`C/clipboard/cleanup.rs`、`A/platform/watchdog.rs` | 用专用合成环境分别测监听开关、前台/隐藏及实际渲染器；给出进程 CPU 时间差、线程、唤醒及复制延迟；不漏收或增加回环。 |
| RULE-001 · 大文本规则边界 | P1 | confirmed | 超过 1 MiB 的新 Regex Ignore 不匹配，仍可能在默认 4 MiB 内被收录；非 Text 检测和测试输入有 256 KiB 限制。不是所有规则都匹配任意全文。 | `16b5efd`；`C/clipboard/rules.rs::within_budget` / `test_rule`、`C/clipboard/rules/detect.rs`、`C/clipboard/ingest.rs` | 明示跳过原因并确定排除策略；按阈值前/等/后测多字节、禁用、重启和敏感保护，测试页与实际行为可解释。 |
| IMG-001 · 高分辨率格式取舍 | P2 | confirmed | 48 MP WebP Rust 路径仍有约 247 MiB 单进程峰值 RSS；同尺寸 PNG ImageIO 更省内存却更慢。非所有格式收益。 | `e62dfd2`；`C/imaging/image_io.rs`、`A/clipboard/view/image_cache.rs`、§12 | 只在确有大图负载时按格式 A/B；对照峰值及耗时，方向/透明/色彩/异常尺寸通过，不损原图。 |
| CLIP-001 · 纯文本副本 | P2 | confirmed | `draft_plain_text` 调 `draft_text`，同一纯文本分别 `to_owned` 给 content 和 search_text；确认复制行为，未量化实际瓶颈。 | `f86f3bb` 基线至 `40e059d`；`C/clipboard/ingest.rs`、`C/db/items.rs` | 先做按大小分配剖析，再评估所有权转移或绑定复用；文本、FTS、去重、富文本原文和编辑回退等价，峰值有复测。 |
| DB-001 · 查询扩展性与写入长尾 | P2 | suspected | CI 合成 5 万条查询比千条慢，写入存在个别高耗时样本；短词 LIKE、排序、锁等待和 runner 干扰待分离，未证实 UI 卡顿。 | `ea45d8b`、`16b5efd`、`40e059d`；`C/db/items.rs`、`C/bench.rs`、§12 | 用 release/sqlx 分段计时及查询计划核对；报告长短词、深页和写入 P50/P95/max，检索、顺序、去重和总数正确。 |
| SEC-001 · 历史路径留存 | P2 | confirmed | 旧 files 行被隐藏而非擦除，备份/覆盖恢复仍可能含路径；常规清空不保证清除这些旧数据。未见外传证据。 | `ca582cf`；`C/backup.rs::merge_items` / `overwrite_import`、`C/db/retention.rs`、[精简说明](LITE_CHANGES.md) | 维护升级提示及合成旧库回归；合并跳过且计数，覆盖恢复有备份且不展示。任何擦除需另定迁移和恢复方案。 |
| PERF-003 · 取消后在途工作 | P2 | suspected | 取消外层任务不保证已执行的 SQLite 或阻塞解码立即停止；当前有票据和许可，是否仍产生可见浪费待测。 | `e62dfd2`；`C/runtime.rs::read_task`、`C/clipboard/storage.rs`、`A/clipboard/view/list.rs` | 快滚、隐藏、换查询、同 key 重试下跟踪队列和完成数；上限有效、旧结果不覆盖、写操作完成，闲置后无持续任务。 |
| CI-002 · macOS 归档签名 | P2 | fixed-unverified | 关闭 updater 签名曾同时关闭应用签名；脚本已修、本地 Apple Silicon 有验证，正式流水线与 Intel 未闭环。 | `40e059d`；`scripts/release/package-native.mjs`、`scripts/ci/check-native-artifacts.mjs` | 两种 Mac 归档解开后严格 codesign、架构/版本、DMG 和 SHA 校验均通过，无 updater 产物。 |
| MAC-002 · 登录启动后卸载辅助进程 | P2 | suspected | 本分支 LaunchAgent 未带上游新增的进程组设置，退出后清理子进程可能被一同结束；本 Fork 未复现。 | `f86f3bb` 对比上游 `f51ce75`；`O/autostart.rs`、`A/platform/uninstall_mac.rs` | 在隔离账户用无害标记子进程对照登录/手动启动，核实能否存活至任务完成；不在真实账户卸载或清数据。 |
| BUILD-001 · 精简残留辨识 | P3 | confirmed | Core manifest 与部分注释仍提单图文件、同步；历史声明、清理代码与图标依赖易被误删。未证实存在独占可删运行依赖。 | `16b5efd`、`ca582cf`；`crates/kwikpaste-core/Cargo.toml`、`C/clipboard/icon.rs`、`scripts/ci/check-forbidden-deps.mjs` | 按四目标依赖树复核；清陈旧说明，保留合法用途与许可证。禁用服务不进入产物，来源图标正常。 |

**MAC-001 的证据链**：`A/health/mod.rs::install` 分流。普通 release 的 `logger::init` 设置 Info；`selftest::init_logging` 设置 Debug，即使二进制为 release 也不同。`Cargo.lock` 锁定 `log 0.4.34`，该 crate `src/macros.rs` 先判断 `max_level()` 再格式化。2026-12-31 仓库外 Rust 1.96.0 离线 release 最小实验，以递增计数器替代两次 Debug 参数：Info 求值 0/2，Debug 2/2。只验证宏语义，未运行用户应用、未测回收量。§12 中自测数据保留原口径。

## 12. 性能基线与优化记录

**读表方式**：组号绑定下列元数据，后续各行继承该组的日期/构建/环境/来源。所有业务输入均为合成夹具；本轮未跑整套性能测试。阶段构建无法精确落到提交的用二进制 SHA-256 前缀，不把它当 Git SHA。未提供的信息记未知，历史数据均需在正式候选上复核。

| 组 | 版本 / 代码或二进制身份 | 设备、OS、架构、构建、日期 | 数据来源与统计 |
| --- | --- | --- | --- |
| W0 历史 | 上游 2.1.1，版本提交 `7f2b24f`，实测二进制 SHA 未给 | Windows x64 便携发布构建，机型/系统小版本/测量日未知；`4b79720` 于 2026-12-22 收录 | [原说明](https://github.com/zhihengdu/KwikPaste/blob/f86f3bba5f0a9ffb83abf9def170f42d07e70b96/README.md)、[CSV](assets/readme/windows-x64-2.1.1.csv)。1000 条含 111 图、6 张 4K，关闭监听，新进程 3 轮中位数。 |
| M0 阶段 | Lite 2.1.3 `fc90167`（`7239e692b49e`）→2.1.4 阶段 `98d0386ef97a`，早于订阅修正 | 2026-12-30，Apple Silicon arm64，macOS 15.7.7 (24G720)，具体机型未列；Rust 1.96.0 release，非正式身份 | [MEMORY_ANALYSIS.md](MEMORY_ANALYSIS.md)，隔离空库 3 轮中位数；另有混合库和规则实验。原反馈 72 MB 缺版本/内存列，不能当基线。 |
| M1 面板对照 | 2.1.4 `ca582cf` + 自测目录注入（`92f7ca5e019e`）→2.1.5 阶段 `d113f19ef4ec`，早于悬停修正 | 2026-12-30，Apple M2 16 GiB，macOS 15.7.7 (24G720) arm64，Rust 1.96.0 release，默认低资源 | [性能报告](PERFORMANCE_2.1.5.md)、[内存 CSV](perf/2.1.5/macos-memory.csv)。空库单轮，循环 100 次；偏好设置另起进程 20 次，早期部分采样有编译干扰。 |
| M2 本地回归 | 2.1.5 `e62dfd2`，二进制 `86775c416358` | 同 M1 机器、日期和 release 测试身份，非正式包 | 同上，CSV 中 `mixed1000-final` / `text10000-final` 各一次新进程，以隐藏 65 s 越过边界；不得把较早 `hidden60` 拼入同轮。 |
| M3 专项 | 2.1.5 研发阶段，应用基准 `e62dfd2`，专项二进制未逐项标 SHA | 同 M1 日期/设备；release 解码探针、Core 基准和单独 Python SQLite 3.43.2 探针 | [图片 CSV](perf/2.1.5/image-decode.csv)、[正文 CSV](perf/2.1.5/large-text.csv)、[SQL 结果](PERFORMANCE_2.1.5.md)。图片每文件每后端独立进程 3 次中位数，正文 12 类 × 6 档。 |
| W1 / W2 CI | 2.1.4 `ca582cf` / 2.1.5 `40e059d` | 2026-12-30 UTC，GitHub 托管 Windows Server 2025 x64，物理设备未知；`cargo test` 测试 profile，非 release | [W1 job 162966550383](https://github.com/zhihengdu/KwikPaste/actions/runs/52660261444/job/162966550383)、[W2 job 163168485753](https://github.com/zhihengdu/KwikPaste/actions/runs/52721586695/job/163168485753)，`C/bench.rs::lite_benchmark`，预热 10 次后排序分位。 |

### 12.1 常驻、唤起及线程

Mac 单元格顺序：**Physical Footprint / RSS / 线程**，内存 MiB，`—` 为本表未取值。`vmmap -summary` 与 `ps` 口径不同，不相加；首帧计时为应用收到触发至根视图帧，不含所有图片就绪或显示器呈现。

| 组与场景 | 旧 | 新 | 解释 |
| --- | --- | --- | --- |
| M0 冷启动隐藏 | 33.2 / 63.14 / — | 29.6 / 62.95 / — | 冷态内存，非启动耗时。 |
| M0 隐藏 120 s | 35.4 / 82.84 / 15 | 31.3 / 82.52 / 13 | `ps` CPU 快照中位均 0.0%，非长时均值；二次首帧中位 3.630→3.460 ms。 |
| M1 冷启动隐藏 | 33.6 / 63.906 / 15 | 30.3 / 64.141 / 15 | 阶段对照，非 M0 相同二进制。 |
| M1 面板打开 | 33.6 / 73.641 / 16 | 33.1 / 73.359 / 16 | 空库。 |
| M1 隐藏 10 s | 37.0 / 83.953 / 13 | 33.2 / 83.828 / 15 | 短时。 |
| M1 隐藏 30 s | 36.7 / 83.641 / 13 | 32.9 / 83.500 / 15 | 两版回收时点不同。 |
| M1 隐藏 60 s | 36.0 / 84.031 / 14 | 32.9 / 83.516 / 16 | 定时器边界，不能保证已执行。 |
| M1 隐藏 120 s | 36.0 / 84.031 / 14 | 32.1 / 83.828 / 14 | 未到 28 MiB 目标。 |
| M1 隐藏 300 s | 35.9 / 73.219 / 14 | 32.1 / 83.781 / 14 | 未到 25 MiB 目标；未观察到新版本相对 120 s 进一步下降。 |
| M1 100 次唤起后隐藏 32 s | 37.5 / 66.453 / 13 | 39.6 / 404.469 / 13 | 新版尚未到 60 s；P50 1.872→1.820 ms，P95 4.267→4.860 ms，100/100 首帧。 |
| M1 独立设置开关 20 次后 65 s | 40.1 / 121.047 / 14 | 43.4 / 120.719 / 15 | 取 `preferences65`，非串联测试；差异待复现。 |
| M2 1000 混合，打开→隐藏 65 s | 58.9 / 210.547 / 21 | 33.8 / 158.062 / 14 | 同一版本不同阶段，非版本差。 |
| M2 10000 文本，打开→隐藏 65 s | 40.6 / 82.375 / 17 | 42.0 / 92.875 / 15 | Footprint 未随 RSS 一同回落。 |

W0 首开后→隐藏 60 s 的中位数：Private Working Set **20.812→2.516 MiB**，总 Working Set **68.027→6.340 MiB**，Private Commit **176.898→90.648 MiB**；首次/二次唤起至首帧 19.495 / 8.032 ms。仅 3 轮，旧版在 30 s 收缩。不同于 Lite 的 60 s 定时，不能用工作集代替 Private Bytes 或与 Mac Footprint 排名。当前 `tools/platform-probes/memory.ps1` 分采 `PrivateWorkingSetSize`、`WorkingSetSize`、`PrivateUsage` 和累计 CPU 秒；单核百分比 = Δ进程 CPU 秒 / Δ墙钟秒 × 100。

### 12.2 图片、正文与数据库

M3 以 640×480 Contain 为目标，`/usr/bin/time -l` 取**独立进程峰值 RSS**。箭头左为 Rust 全解码再缩放，右为实际选路；单次 UI 任务可与独立磁盘任务重叠。

| 合成输入 | 耗时 ms | 峰值 RSS MiB | 判读 |
| --- | --- | --- | --- |
| JPEG 3840×2160 | 62.676→15.836 | 51.609→11.516 | ImageIO 在该样本两项均下降。 |
| JPEG 8000×6000 | 352.190→44.451 | 207.922→17.984 | 已做原生降采样。 |
| PNG 8000×6000 | 604.019→747.058 | 247.141→72.875 | 内存优先，耗时变长。 |
| PNG 64×8000 | 6.401→18.506 | 6.672→7.344 | 窄长图两项均无收益。 |
| WebP 8000×6000 | 750.949→747.602 | 246.812→246.828 | 两边实际均为 Rust；报告另测强走 ImageIO 约 374.9 MiB，已舍弃。 |

M3 `C/bench.rs::profile_large_text`：独立夹具 `maxTextMb=0`，每种类型一次，每次仅当前一条记录，取 12 种输入中位数。**5/10 MiB 不代表默认可收录**。正文一致性有断言，不推断 P95。

| 大小 | 1 KiB | 10 KiB | 100 KiB | 1 MiB | 5 MiB | 10 MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 列表 ms | 0.220 | 0.144 | 0.146 | 0.191 | 1.459 | 3.026 |
| 旧双读预览 ms | 0.213 | 0.376 | 0.543 | 1.774 | 8.364 | 14.973 |
| 合并预览 ms | 0.256 | 0.497 | 0.822 | 1.538 | 6.117 | 11.983 |

M3 `scripts/perf/sqlite-read.py` 复用真实投影，10000 条，首页/深页/FTS（µs）：默认 **57.4 / 424.1 / 10062.1**，1024 KiB **57.1 / 621.0 / 10873.9**，512 KiB **57.1 / 620.7 / 10841.5**。首页排序索引、来源主键连接，FTS 最终排序临时 B-tree。M0 早期简化 SQL 亦无缩缓存稳定收益；两组 SQL 不同，均非应用 sqlx 端到端值。

W1/W2：每格 **P50 / P95，单位 µs**，正则未命中 1000 次；检索和写入各 100 次，检索词命中约 1%，`list_items` 含总数，`store` 含构造及存储。不同 runner 的单次运行只看量级。

| 场景 | W1 2.1.4 | W2 2.1.5 |
| --- | ---: | ---: |
| 0 / 10 条正则未命中 | 0.0 / 0.1；4.8 / 5.0 | 0.0 / 0.1；4.7 / 4.9 |
| 50 / 100 条正则未命中 | 24.0 / 32.3；47.7 / 52.4 | 23.9 / 24.6；47.0 / 52.1 |
| 1000 条检索 | 605.5 / 660.1 | 606.3 / 638.6 |
| 10000 条检索 | 1159.2 / 1225.8 | 1151.7 / 1315.4 |
| 50000 条检索 | 5060.9 / 5579.7 | 4482.2 / 5443.0 |
| 1000 条写入 | 711.9 / 1446.7 | 683.2 / 1415.5 |
| 10000 条写入 | 682.7 / 956.5 | 696.1 / 953.6 |
| 50000 条写入 | 709.2 / 1205.7 | 683.6 / 1063.6 |

W2 三档写入 max 约 255 / 364 / 348 **ms**，与 P95 相差大，待排查；没有证据归因到磁盘或调度。M0 另测 release 合成正则未命中：0/10/50/100 条，三轮各 10000 次，单次均值的中位数 10/1107/2528/4929 **ns**，编译时间中位数 7/755/833/1573 µs；不可与 W1/W2 的 test profile 作版本对比。

### 12.3 缺口和目标

Mac 隐藏 120 s Footprint ≤28 MiB、深闲置 ≤25 MiB、唤起首帧 P95 ≤30 ms；Windows 空闲 CPU ≤单核 0.5%、首帧 P95 ≤100 ms，均为原报告目标。M1 首帧单轮低于目标，内存未达。缺少当前正式包冷启动到可用时间、生产监听唤醒/小时、长时线程趋势、Windows Lite 三种内存及 WARP 性能、恢复分位、2.1.5 正式包体积。§15 仅列已发布附件字节数。没有用理论估算填补缺失项。

## 13. Windows 无 GPU 兼容状态

[现有操作说明](WINDOWS_NO_GPU.md)。先完全退出已有实例，以下三条**择一**；第二实例只能转交命令。`A/platform/mod.rs::select_renderer` 识别第一个 `--renderer=`，只认以下小写值，未知值返回错误。主程序命令行覆盖 `general.renderer`，默认 auto，重启生效。

```powershell
.\KwikPaste.exe --renderer=auto
.\KwikPaste.exe --renderer=hardware
.\KwikPaste.exe --renderer=software
```

| 路径 | 当前实现 | 边界 |
| --- | --- | --- |
| auto / hardware | `G/gpui-pre-windows/src/directx_devices.rs::get_adapter` 遍历 DXGI 非软件适配器；`get_device` 显式 adapter + `D3D_DRIVER_TYPE_UNKNOWN`，请求 FL 11.1/11.0/10.1 及 StructuredBuffer。`directx_renderer.rs::validate_hardware` 试建 1×1 交换链资源、全局对象和着色器管线。 | 候选失败继续下一个，auto 无可用候选时才转 WARP。hardware 直接报错，不擅自改为软件。仍需可用 D3D/DXGI 运行时和桌面会话。 |
| software | 跳过硬件枚举，用空适配器 + `D3D_DRIVER_TYPE_WARP`，再从设备取回适配器。`platform.rs` 禁用 DirectComposition，用不透明 HWND 交换链。 | `directx_atlas.rs` 初始页 512，硬件默认 1024。`low_resource` 强制低开销，不改偏好；`ListModel::set_visible_only` 取消额外预取，共享 UI 解码许可，不等于无图形资源。 |
| 安装器 | `S/stub/mod.rs` 解压，`KwikPaste.exe --setup` → `A/setup/mod.rs::run_app` → `A/intro/install.rs::run`，默认 Auto → `WindowsPlatform::new(false)`。 | 共用设备策略，无单独无 GPU 安装包；不能推断外壳透传所有应用参数。静默安装不证明安装 UI 出帧。 |
| 恢复 | GPUI `platform.rs` 检测丢失；按检测后 0/100/250/500/1000/2000/4000/8000 ms 尝试，失败后 Auto 可在下轮切 WARP，进程内保持回退；重建可改用 HWND。 | 8 次耗尽标 failing 并暂停，明确 recheck 可解除暂停；`A/platform/watchdog.rs` 定期检查并可请求有序重启。脚本验证退出码 70。未证明所有驱动可恢复。 |
| 补丁与断言 | `G/patches/gpui-pre-windows/`：0017 显式设备、0018 软件 HWND、0019 能力校验与恢复上限，沿用 0003 恢复设施。`A/selftest.rs` 断言 `software_renderer()` 且 `shown && frames > 0`。 | CI 设 `KWIKPASTE_SELFTEST=1` 和 `--selftest-smoke --selftest-expect-warp`，auto 另加 `--selftest-no-hardware`。后端日志受 WIN-002 限制。 |

**矩阵基准 `40e059d`**：“已编译”仅指对应目标 release 二进制产出；自动化列只记实际结果，脚本存在不能算通过。最近 CI 见 §15。

| 场景 | 已实现的路径 | 已编译 | 自动化运行结果 | 真实设备 / 待验 |
| --- | --- | --- | --- | --- |
| Windows x64 | auto / hardware / software，安装与便携 | 是 | Check 通过；Smoke、WARP、恢复、CPU、安装体积跳过 | 用户 x64 未验 |
| Windows ARM64 | 同代码 | 是，x64 runner 交叉编译 | 计划 windows-11-arm 冒烟，跳过 | ARM64 真机未验 |
| 无硬件 GPU | 强制软件及 auto 模拟 | 两目标含代码 | 两条 WARP 冒烟跳过 | 实际无 GPU 未验 |
| 无 vGPU 虚拟机 | 通用回退 | 同上 | 无专门结果 | 未验安装、绘制和长驻 |
| Microsoft Basic Display Adapter | 走枚举和能力判断 | 同上 | 未模拟该驱动 | 未验 |
| RDP | 通用设备选择、唤醒重检 | 同上 | 无会话切换结果 | 未验连接/断开/重连 |
| 高 DPI | 现有文字缩放和面板定位 | 同上 | 无 WARP 组合结果 | 未验切换比例与文字清晰度 |
| 多显示器 | `O/win/monitor.rs`、`A/platform/native_windows.rs` | 同上 | 无实屏切换结果 | 未验跨屏、拔插、粘贴目标 |
| 锁屏、唤醒、设备丢失 | 通知、recheck、退避和看门狗 | 同上 | `device-loss.ps1` 定义 0/3/1000 次失败注入，未跑到 | 物理 Reset/Removed 及反复锁屏未验 |

专用桌面验收顺序：安装/便携首次启动 → 验实际设备与出帧 → 不抢焦点、合成文本/图、检索粘贴 → 隐藏 120 s 采样 → 设备切换和恢复。按模式分开记录驱动、DPI、日志摘要及探针事件。开发机和用户环境没有被当作本次验收设备。

## 14. 技术决策与历史实验

版本即决策落点；表中“重评”是后续建议。无选型记录时只陈述约束，不为原作者补动机。

| 编号 / 时间 | 采用方案与有据原因 | 替代项、实验、局限及重评条件 | 源码 / 提交 |
| --- | --- | --- | --- |
| ADR-01 · 2026-10 原生 | Rust 业务和系统层、GPUI 原生界面，组件库经 UI 隔离；非激活窗口和可控的平台初始化为硬约束。 | 原 1.x Tauri/React 只修 bug；选择 GPUI 胜过其他原生框架的全面对照和最初动机待确认。仅在平台功能无法满足时重评；禁止原生引入 WebView。 | `3d7f880`、`a6b071c`、`A/platform/mod.rs`、`U/lib.rs`、AGENTS.md。 |
| ADR-02 · 2.1.4–5 | 保留 GPUI、D3D11，WARP 与硬件共用 UI 和渲染管线；避免无可用硬件时直接启动失败。 | 独立 Win32 列表仅是 WARP 反复失败的备选，未实现、无对照；须先取得 §13 证据。 | `ca582cf`、`e62dfd2`、`G/upstream.json`、[Windows 说明](WINDOWS_NO_GPU.md)。 |
| ADR-03 · Lite 2.1.3 | 简化为本地剪贴板，去同步、扩展、发现、相关发布和联网更新。符合明确需求；历史逐项收益未测。 | 保留代码只关入口无法证明服务及依赖退出构建。当前通过四目标依赖检查；不可因复用上游整包恢复。范围变化才重评。 | `c863f6f`、`16b5efd`、`fc90167`、`Cargo.toml`、`R/channel.rs`。 |
| ADR-04 · 2.1.4 | 文件格式整次拒收，避免把附带文本/位图当作普通历史；不破坏旧库与覆盖恢复。 | 识别路径字符串会误伤代码和路径文本；物理删除不同于隐藏。若另有明确擦除需求，先设计备份/迁移。 | `ca582cf`、`C/clipboard/read.rs`、`C/backup.rs`、[Lite 边界](LITE_CHANGES.md)。 |
| ADR-05 · 原生→2.1.5 | 延续 SQLite/sqlx、FTS5 与 1.x 已发迁移，保持库、备份与 LF/CRLF 校验兼容。 | 未做换库对照。Python 两次缓存探针无稳定收益，保留当前缓存；重评需真实 sqlx、计划和内存证据，不默认加 mmap 或定时全库 VACUUM。 | `e4c4615`、`68a80d6`、`C/db/init.rs`、`C/db/items.rs`、`5a93626`、§12。 |
| ADR-06 · 原生→2.1.5 | 独立 watcher 和 CoreRuntime，GPUI 用事件接入；可重建读取随调用方取消，写入不随窗口取消。 | 2 worker / 4 blocking / 池 3 的精确选值原因待确认，非最优证明。不对共享连接盲目 interrupt；队列与耗时有证据才调并发。 | `d8202f0`、`e62dfd2`、`C/runtime.rs`、`C/env.rs`、`C/clipboard/storage.rs`。 |
| ADR-07 · 2.1.4–5 | 稀疏分页、图集缩小、可见项优先软预算、独立 UI/磁盘解码许可，避免可见位图互相淘汰。 | M0 首轮 60 s IOAccelerator dirty 8192→4320 KiB，IOSurface 同为 6880 KiB。不能归因到 2/8 MiB 单一参数，精确预算依据待确认。反复重解码或抖动再调。 | `0029e2e`、`ca582cf`、`e62dfd2`、`A/clipboard/view/image_cache.rs`、`G/gpui-pre-apple/src/metal_atlas.rs`。 |
| ADR-08 · 2.1.4–5 | 保留面板和原生句柄，隐藏释缓存；用一个可取消计时任务，尽量保住焦点、粘贴目标和再唤起。 | A 保留 + B 释放安全资源；C 销毁重建、空壳窗口未完整 A/B，不能说已证伪。先修 MAC-001 并定位固定成本；不加频繁强制工作集收缩。 | `b778eb0`、`ca582cf`、`e62dfd2`、`323fa0a`、`A/platform/trim.rs`、§12。 |
| ADR-09 · 2.1.5 | JPEG/PNG 采用 ImageIO；大 WebP 保留受限 Rust，Windows 保留 WIC。 | M3 大 WebP 原生峰值更高，PNG 可能更慢；新 OS/解码器或输入分布改变时再做逐格式实验。 | `e62dfd2`、`C/imaging/image_io.rs`、`A/clipboard/view/image_cache.rs`。 |
| ADR-10 · 2.1.5 | Fork 只发 GitHub 包，正式更新源关闭，不沿用上游私有签名；Mac 单独保留应用签名。 | 向 Tauri 全局透传 `--no-sign` 不可用；ad-hoc 不能替代 Apple 公证。只有具备独立渠道、签名与升级验证后才重评自动更新。 | `f845efd`、`40e059d`、`scripts/release/package-native.mjs`、`scripts/release/publish-lite.mjs`。 |

## 15. CI/CD 和 Release 状态

2026-12-31 09:34 +08:00 复核。`gh auth status` 已认证；`gh workflow list --all` 共 11 个 active；`gh run list --limit 15` 仅 6 次，均 `workflow_dispatch`：4 failure / 1 cancelled / 1 queued / 0 success。`gh release list --limit 10` 仅 1 个。审计未主动触发、重跑或取消工作流。

### 15.1 运行证据

逐次 `gh run view` 核对 headSha/jobs/status/conclusion/url；下表时间为 2026 年 UTC 创建→结束，排队标最后更新时间。短 SHA 对应完整 Git 对象见表后。

| 工作流 / Run ID | 时间 UTC | headSha | 结果 | 失败任务、原因及后续 |
| --- | --- | --- | --- | --- |
| [Native CI 52721586695](https://github.com/zhihengdu/KwikPaste/actions/runs/52721586695) | 12-30 09:30:13→09:45:17 | `40e059d` | failure | Windows x64 Check、x64/ARM64 Build 成功。Mac Intel/Apple Silicon Build、Core/OS/updater 测试均因 hosted runner 未接单取消；Smoke、Installer size 跳过。无本 SHA 后续成功重建。 |
| [Native CI 52716748484](https://github.com/zhihengdu/KwikPaste/actions/runs/52716748484) | 12-30 09:00:03→09:17:44 更新 | `323fa0a` | queued | 当前 `run view` jobs 为空；Jobs API `filter=all` 可见此前 Win Check 和两 Build 成功，Mac 取消（Apple Silicon 注解未接单）。保留 run 级 queued，不推断必定在执行或已成功。 |
| [Native CI 52715103800](https://github.com/zhihengdu/KwikPaste/actions/runs/52715103800) | 12-30 08:49:02→09:00:29 | `5a93626` | cancelled | **代码问题**：Win Check job `163146656290` Clippy `needless_return`，`A/platform/trim.rs` 当时第 55 行，exit 101；两 Win 编译通过，Mac 取消。`323fa0a` 修正，W2 Check 验证。整体取消原因未单独确认。 |
| [Native Release 52692209781](https://github.com/zhihengdu/KwikPaste/actions/runs/52692209781) | 12-30 06:08:39→06:25:39 | `ca582cf` | failure | 旧流程手动演练。Prepare、Win 双 Build 成功；两个 Mac Build 未获 runner；Install test、Update manifest 跳过。无 2.1.4 Tag/Release。 |
| [Native CI 52660261444](https://github.com/zhihengdu/KwikPaste/actions/runs/52660261444) | 12-30 02:08:10→02:23:14 | `ca582cf` | failure | Win Check 与两 Build 成功；三个 Mac job 未获 runner，冒烟、安装体积跳过。后来改版，未见该 SHA 成功 CI。 |
| [Native Release 52459892640](https://github.com/zhihengdu/KwikPaste/actions/runs/52459892640) | 12-29 05:53:10→06:18:09 | `fc90167` | failure | 旧流程在 Tag 上手动运行；Win 双 Build、Intel Build 成功，Apple Silicon 未获 runner；安装和清单跳过。公开 Release 时间早于本次运行，不能据此认定附件均来自该 run。 |

| 版本 | 完整 headSha（也可 `git rev-parse <短 SHA>`） |
| --- | --- |
| 2.1.3 | `fc9016771dbc90f2a25f6a60aa77f21ff2fdc4be` |
| 2.1.4 | `ca582cf4c60356b3f7c50e0a21786456de0bce40` |
| 2.1.5 报告基准 / CI 脚本 | `e62dfd2ffe3b08609a2e821dda86ccb8acc23457` / `f845efd796d6ed5604b2c2cbf28abf34bf488497` |
| 2.1.5 文档 / lint 修正 | `5a93626577b6006605974da38f481458e947e78f` / `323fa0afac053d60de9f9296015bf0d12decdd4f` |
| 2.1.5 打包修正 | `40e059d4ddab57d41c6ddf37bb60f08e6c116891` |

四次 failure 的 `--log-failed` 为空；进一步查 check-run annotations，Mac 任务多次分配 hosted runner 未成功，部分有容量提示。最近三个 job：`163168486177`、`163168486188`、`163168486324`。属于基础设施阻塞，**无法判断未执行的 macOS 步骤是否会通过**。W2 Windows 日志中 App 213、Core 479 通过（Core 另 5 忽略），规则启停、旧设置、文件否决、纯文本、取消读等通过。该 run 的 artifacts 只有两个 Windows 二进制压缩包，无 `panel-invariants-x86_64-pc-windows-msvc`；不可当作安装包或 WARP 数据。

### 15.2 当前流水线和交付条件

| 入口 | 执行顺序及限制 |
| --- | --- |
| [native-ci.yml](../.github/workflows/native-ci.yml) | main push/PR 路径过滤或手动；同 ref 可取消前序。Windows x64 检查 vendor、迁移、UI、渠道、四目标依赖、fmt、clippy、测试；手动加合成基准。另有 Mac Intel 测试及四目标 release 编译。整个 build 矩阵成功后跑冒烟/平台探针、Windows setup 体积（>6.5 MiB 警告，>7 MiB 失败）。仅本文与 AGENTS 的提交不命中路径过滤。 |
| [native-release.yml](../.github/workflows/native-release.yml) | 监听 `v2.*` / `lite-v2.*` 标签或手动。Fork 要 `lite-v${version}`，手动默认 dry run，发布输入只允许 Fork main。检查 workspace/lock/双语 changelog；正式 Lite 必须 **main 同 SHA 已成功 Native CI**。`production-identity` 四目标编译，`package-native.mjs`、包契约、DMG 签名、Win x64 当前用户/所有用户、系统门槛和便携测试。 |
| [publish-lite.mjs](../scripts/release/publish-lite.mjs) | `publish-lite` 依赖 prepare/build/install-test；复核成功 CI、main 未前进、既有 Tag 未漂移、8 个包名称及大小、生成 `SHA256SUMS.txt`，只建立/填充草稿。公开前需人工下载验包；不覆盖已公开版。**文档提交也会改变 main SHA**，后续应以最终候选 SHA 重新核验。 |
| 其他入口 | `.github/workflows/` 下 `native-install-over-1x.yml`、`native-update-e2e.yml` 是单独验收；`channel-pointer.yml` / `channel-pointer-v2.yml` 限原仓库。`pr-check.yml`、`release.yml`、`nightly.yml`、`share-test-build.yml`、`announcements.yml` 不作为本次 Lite 成功依据。 |

### 15.3 唯一公开 Release 的附件

[KwikPaste Lite 2.1.3 · Windows / macOS](https://github.com/zhihengdu/KwikPaste/releases/tag/lite-v2.1.3)，`lite-v2.1.3` → `fc90167`，2026-12-29 05:51:24 UTC，Latest，非草稿、非预发布。下表为 `gh api repos/zhihengdu/KwikPaste/releases/latest` 返回的附件元数据，**6 个包 + 2 份校验文件**，本次未下载或运行安装包。

| 平台 / 用途 | 下载 | 字节 |
| --- | --- | ---: |
| Windows x64 安装 | [KwikPaste_2.1.3_x64-setup.exe](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/KwikPaste_2.1.3_x64-setup.exe) | 6449532 |
| Windows x64 便携 | [KwikPaste_2.1.3_x64_portable.zip](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/KwikPaste_2.1.3_x64_portable.zip) | 8883622 |
| Windows ARM64 安装 | [KwikPaste_2.1.3_arm64-setup.exe](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/KwikPaste_2.1.3_arm64-setup.exe) | 6293836 |
| Windows ARM64 便携 | [KwikPaste_2.1.3_arm64_portable.zip](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/KwikPaste_2.1.3_arm64_portable.zip) | 8435007 |
| Apple Silicon 安装 | [KwikPaste_2.1.3_aarch64.dmg](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/KwikPaste_2.1.3_aarch64.dmg) | 9580810 |
| Apple Silicon 应用归档 | [KwikPaste_2.1.3_aarch64.app.tar.gz](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/KwikPaste_2.1.3_aarch64.app.tar.gz) | 8916319 |
| Windows 校验 | [SHA256SUMS-Windows.txt](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/SHA256SUMS-Windows.txt) | 394 |
| macOS 校验 | [SHA256SUMS.txt](https://github.com/zhihengdu/KwikPaste/releases/download/lite-v2.1.3/SHA256SUMS.txt) | 195 |

2.1.3 缺 Intel Mac DMG 和 app 归档。Release 说明称 Windows 未用 Authenticode，未完成 Windows 安装启动测试；Mac 为 ad-hoc、未公证。2.1.5 目标另含 Intel Mac 两包，尚无正式附件或草稿。Fork 无自动更新清单/镜像，需手动升级；旧包校验文件分平台，不能假设只有一份。

## 16. 后续优化路线图

以下是建议，未获实施或发布授权。每项按 ID 继承 §11 的具体文件、现象和验收条件；成本小/中/大是相对范围，收益均需实测。修复按依赖顺序合入候选后，最终打包以同一 SHA 为准。

### 16.1 下一次迭代优先处理

| 顺序 / ID | 建议操作与预期收益 | 成本、风险、依赖 | 测试及完成条件 |
| --- | --- | --- | --- |
| 1 · CI-001 P0 | 查旧 queued 运行、Mac 容量和 runner 标签；可用后验证最终 main。若持续相互阻塞，评估分平台 build→smoke，避免 Windows 探针陪跳。 | 中；依赖 GitHub 容量和后续 CI 授权；拆分易漏矩阵。 | 保持四目标及总门禁。所有必需 job 为 success、Windows 探针可下载；仅 Build 成功不关闭。 |
| 2 · MAC-001 P1 | 把两次 API 调用移出 Debug 参数，再记录返回量，先让 production 与 selftest 执行一致。 | 小；需 Apple Silicon release、测试数据目录和可控日志级别；防止后台回收影响再唤起。 | 核对 60/300 s 触发与取消，至少 3 轮采 65/120/305 s 及 100 次唤起，记录 Footprint、RSS、P95；不以达标倒推是否调用。 |
| 3 · WIN-001 P1 + WIN-002 P2 | 先补实际设备可观测性，再取得 x64 安装、强制软件、模拟无硬件、实际无 GPU 及恢复证据，保障核心设备可用。 | 中至大；依赖 CI、专用 Windows 桌面和设备矩阵；避免破坏硬件模式、焦点和看门狗。 | §13 逐格记录；双架构冒烟、x64 故障注入、空闲 CPU/内存、安装和跨屏按实测填表。 |
| 4 · RULE-001 P1 | 明确阈值超限如何提示、排除规则如何处置；优先界面说明和测试反馈，避免误判“未匹配”。 | 中；需先确认超限策略，不能静默扩大回溯预算或改变旧规则。 | 256 KiB/1 MiB/4 MiB 边界、字面量/旧正则、独立启停与敏感过滤；中英提示和实际收录一致。 |
| 5 · RELEASE-001 P1 + CI-002 P2 | 先纠正未发版入口，再按最终候选做签名与安装验收，核实正式包可获取。 | 中；依赖 CI-001 及后续独立发版授权；main 变化会使旧 CI 不再满足发布。 | Mac 两架构 DMG 与 tar、Windows 两架构 setup 与便携，合计 8 包 + sums；安装、升级、下载校验和公开状态逐项核实。 |

### 16.2 后续有条件处理

| ID | 条件与实施建议 | 收益 / 成本 / 风险 | 复测与停止条件 |
| --- | --- | --- | --- |
| PERF-001 P1 | MAC-001 复测后若循环仍增长，分开面板、设置、大图，追踪订阅、位图、IOSurface、图集。 | 定位长期驻留；中至大；销毁窗口会影响句柄和焦点。 | 对照空库/混合/万条，复现增长后再做局部释放；无持续趋势不定性泄漏。 |
| PERF-002 P1 | 有后台负载证据后区分 watcher、watchdog、cleanup、vsync；再试自适应监听。 | 降无效唤醒；中；慢轮询会漏短序列，必须保留稳定等待和写回保护。 | 同桌面空闲与连续复制分别记录延迟、丢失、重复、CPU 和唤醒；不以单点 CPU 通过。 |
| PERF-003 P2 | 先在合成快滚下计排队/取消/完成；只处理已证明的在途浪费。 | 降无效读；中；取消共享 SQL 或写入有一致性风险。 | 同路径旧结果不得回填，隐藏后排队归零，许可不早还，写入回归通过。 |
| CLIP-001 P2、DB-001 P2 | 大文本分配或慢查询可复现时，再比较纯文本所有权转移、同值绑定复用和查询计划。 | 降峰值和尾延迟；中至大；读写契约、排序和 FTS 一致性优先。 | Core release 1k/10k/50k，不同词长、深页、正文大小和并发写入；按问题分别复测，无稳定收益停止。 |
| IMG-001 P2 | WebP/窄 PNG 确有负载时试针对性路径，保留 ImageIO 已验证部分。 | 缓解峰值或延迟；中；格式差异及画质风险。 | 使用原 CSV 同尺寸、独立进程、EXIF 8 方向与透明图；同时报告耗时/峰值。 |
| MAC-002 P2 | 隔离登录启动最小复现后再评估上游局部变更，无需合并上游。 | 提高退出交接可靠性；中；涉及 LaunchAgent 存量设置。 | 独立测试账户核对登录、手动、自启开关和辅助进程退出，测试不读写用户数据。 |

### 16.3 暂缓处理

| ID | 暂缓项 / 原因 | 重启条件与验收 |
| --- | --- | --- |
| SEC-001 P2 | 主动清除旧文件历史；当前策略优先可恢复。成本大，误删不可逆。 | 有独立需求、备份恢复演练和明确迁移策略后再做。维持升级说明，先在合成旧库验证合并/覆盖/回退。 |
| BUILD-001 P3 | 大范围依赖裁剪；确认的是旧注释，未确认包体瓶颈。注释维护成本小，盲删依赖可能破坏图标/兼容。 | 四目标 `cargo tree`、包体占比或构建剖析定位实际独占项，再做功能与安装回归。 |
| PERF-001 P1 | 图形设备/原生窗口销毁式深休眠成本大，影响热键、首帧、焦点和粘贴目标。 | 只有安全释放仍不足且有图形持有证据时，做三方案隔离对照，覆盖多屏、锁屏、恢复。 |

### 16.4 不建议处理

不重做已落地的 ImageIO、列表按需加载、解码许可和规则开关；不全量切 WebP 到 ImageIO（IMG-001），不盲降 SQLite 缓存或定期全库收缩（DB-001），不提升工作集收缩频率制造低读数（PERF-002），不绕过 CI/验签、移动 Tag、重开上游渠道或恢复已裁服务（CI-001、CI-002、BUILD-001）。依据与重评条件见 §14。

## 17. 关键源码阅读索引

按问题从左到右读。链接指向实际文件，优先搜索符号，避免依赖行号。

| 问题 | 阅读顺序 | 检查点 / 测试 |
| --- | --- | --- |
| 启动和退出 | [main.rs](../crates/kwikpaste-app/src/main.rs) → [A/platform/mod.rs](../crates/kwikpaste-app/src/platform/mod.rs) → [core_host.rs](../crates/kwikpaste-app/src/core_host.rs) → [A/health/mod.rs](../crates/kwikpaste-app/src/health/mod.rs) → [crash.rs](../crates/kwikpaste-app/src/health/crash.rs) → [single_instance.rs](../crates/kwikpaste-os/src/single_instance.rs) | 先看身份、单实例与降级分支，再看 Core 或平台错误。 |
| 收录、漏复制与写回环 | [watcher.rs](../crates/kwikpaste-core/src/clipboard/watcher.rs) → [backend.rs](../crates/kwikpaste-core/src/clipboard/backend.rs) → [read.rs](../crates/kwikpaste-core/src/clipboard/read.rs) → [ingest.rs](../crates/kwikpaste-core/src/clipboard/ingest.rs) → [guard.rs](../crates/kwikpaste-core/src/clipboard/guard.rs) → [persist.rs](../crates/kwikpaste-core/src/clipboard/persist.rs) | 序号、格式、过滤、哈希；`file_marker_vetoes_all_representations_but_plain_paths_survive`。 |
| 编号、正则和开关 | [rules.rs](../crates/kwikpaste-core/src/clipboard/rules.rs) → [detect.rs](../crates/kwikpaste-core/src/clipboard/rules/detect.rs) → [custom_rules.rs](../crates/kwikpaste-app/src/preferences/view/custom_rules.rs) → [store.rs](../crates/kwikpaste-core/src/settings/store.rs) → [lite_tests.rs](../crates/kwikpaste-core/src/clipboard/rules/lite_tests.rs) | `identifiers_are_whole_ascii_segments_with_configurable_bounds`、`disabled_entries_are_absent_and_only_changed_patterns_are_compiled`。 |
| 设置和旧版兼容 | [model.rs](../crates/kwikpaste-core/src/settings/model.rs) → [lenient.rs](../crates/kwikpaste-core/src/settings/lenient.rs) → [delta.rs](../crates/kwikpaste-core/src/settings/delta.rs) → [schema.rs](../crates/kwikpaste-app/src/preferences/schema.rs) → [settings.rs](../crates/kwikpaste-app/src/platform/settings.rs) → [settings_fixtures.rs](../crates/kwikpaste-core/tests/settings_fixtures.rs) | 缺字段默认值、整数组写回、重启与即时应用。 |
| 图片峰值与缩略图 | [imaging.rs](../crates/kwikpaste-core/src/imaging.rs) → [image_io.rs](../crates/kwikpaste-core/src/imaging/image_io.rs) → [storage.rs](../crates/kwikpaste-core/src/clipboard/storage.rs) → [image_cache.rs](../crates/kwikpaste-app/src/clipboard/view/image_cache.rs) → [viewer.rs](../crates/kwikpaste-app/src/clipboard/view/viewer.rs) → [imaging.rs](../crates/kwikpaste-os/src/win/imaging.rs) → [image-decode.py](../scripts/perf/image-decode.py) | 先区分 UI/磁盘和实际后端；`decode_supported_formats_by_content`、`ensure_thumbnail_generates_then_caches`。 |
| 列表、取消和大文本 | [list_model.rs](../crates/kwikpaste-app/src/clipboard/model/list_model.rs) → [list.rs](../crates/kwikpaste-app/src/clipboard/view/list.rs) → [previewing.rs](../crates/kwikpaste-app/src/clipboard/view/list/previewing.rs) → [core_source.rs](../crates/kwikpaste-app/src/clipboard/source/core_source.rs) → [runtime.rs](../crates/kwikpaste-core/src/runtime.rs) → [preview.rs](../crates/kwikpaste-core/src/presenter/preview.rs) → [bench.rs](../crates/kwikpaste-core/src/bench.rs) | `low_resource_hide_invalidates_pending_pages`、`cancelled_read_drops_its_runtime_work`、`profile_large_text`。 |
| FTS、清理和迁移 | [init.rs](../crates/kwikpaste-core/src/db/init.rs) → [C/db/items.rs](../crates/kwikpaste-core/src/db/items.rs) → [retention.rs](../crates/kwikpaste-core/src/db/retention.rs) → [cleanup.rs](../crates/kwikpaste-core/src/clipboard/cleanup.rs) → [sqlite-read.py](../scripts/perf/sqlite-read.py) → [check-migration-parity.mjs](../scripts/ci/check-migration-parity.mjs) | 投影、短词与 offset；`published_migrations_keep_released_checksums`。 |
| 常驻与 Mac 休眠 | [trim.rs](../crates/kwikpaste-app/src/platform/trim.rs) → [logger.rs](../crates/kwikpaste-app/src/health/logger.rs) → [selftest.rs](../crates/kwikpaste-app/src/selftest.rs) → [view.rs](../crates/kwikpaste-app/src/preferences/view.rs) → [O/mac/mod.rs](../crates/kwikpaste-os/src/mac/mod.rs) → [metal_atlas.rs](../third_party/gpui/gpui-pre-apple/src/metal_atlas.rs) → [macos-memory.sh](../scripts/perf/macos-memory.sh) | 区分普通/自测日志，再看关闭订阅、计时和图集。 |
| Windows 无 GPU | [directx_devices.rs](../third_party/gpui/gpui-pre-windows/src/directx_devices.rs) → [directx_renderer.rs](../third_party/gpui/gpui-pre-windows/src/directx_renderer.rs) → [platform.rs](../third_party/gpui/gpui-pre-windows/src/platform.rs) → [watchdog.rs](../crates/kwikpaste-app/src/platform/watchdog.rs) → [upstream.json](../third_party/gpui/upstream.json) → [gpui-pre-windows](../third_party/gpui/patches/gpui-pre-windows) | 先查请求与实际后端，再查退避与重启；走补丁队列。 |
| Windows 探针 | [common.ps1](../tools/platform-probes/common.ps1) → [panel-invariants.ps1](../tools/platform-probes/panel-invariants.ps1) → [device-loss.ps1](../tools/platform-probes/device-loss.ps1) → [vsync-idle.ps1](../tools/platform-probes/vsync-idle.ps1) → [memory.ps1](../tools/platform-probes/memory.ps1) | 仅专用桌面，先查清理范围；按 §13 建矩阵。 |
| 热键、焦点和粘贴 | [hotkey.rs](../crates/kwikpaste-app/src/platform/hotkey.rs) → [tray.rs](../crates/kwikpaste-app/src/platform/tray.rs) → [A/platform/panel.rs](../crates/kwikpaste-app/src/platform/panel.rs) → [paste.rs](../crates/kwikpaste-app/src/platform/paste.rs) → [C/ops/items.rs](../crates/kwikpaste-core/src/ops/items.rs) → [O/mac/panel.rs](../crates/kwikpaste-os/src/mac/panel.rs) → [O/win/panel.rs](../crates/kwikpaste-os/src/win/panel.rs) | `PanelCommand`、`show_without_activating`、`prepare_paste`，核对原前台窗口。 |
| 备份与精简残留 | [backup.rs](../crates/kwikpaste-core/src/backup.rs) → [tests.rs](../crates/kwikpaste-core/src/backup/tests.rs) → [readable_export.rs](../crates/kwikpaste-core/src/readable_export.rs) → [icon.rs](../crates/kwikpaste-core/src/clipboard/icon.rs) → [check-forbidden-deps.mjs](../scripts/ci/check-forbidden-deps.mjs) | 区分合并、覆盖、可读导出；来源图标仍需支持。 |
| 安装与发布 | [install.rs](../crates/kwikpaste-app/src/intro/install.rs) → [pack.rs](../crates/kwikpaste-setup/src/bin/pack.rs) → [cli.rs](../crates/kwikpaste-setup/src/cli.rs) → [channel.rs](../crates/kwikpaste-updater/src/channel.rs) → [R/lib.rs](../crates/kwikpaste-updater/src/lib.rs) → [package-native.mjs](../scripts/release/package-native.mjs) → [publish-lite.mjs](../scripts/release/publish-lite.mjs) → [check-native-artifacts.mjs](../scripts/ci/check-native-artifacts.mjs) | 再看 §15；区分身份、演练、草稿及 Latest。 |

## 18. 已完成与待完成任务

| 状态 | 工作 | 验证到哪里 |
| --- | --- | --- |
| verified | Lite 去服务、规则启停与热更新、文件格式否决、轻量文本、取消调用方不终止写入 | 已提交；W2 Check 的依赖守卫和相应单元测试。`C/clipboard/rules/lite_tests.rs` 包含 `live_update_rejection_restart_and_reset_preserve_history`，`C/runtime.rs` 含 `cancelled_caller_does_not_abort_a_write`。范围限逻辑和测试平台。 |
| verified | Windows 深闲置 cfg 的 Clippy 修复 | `323fa0a` 及 `40e059d` Windows Check 成功。不是 Mac 堆回收结论。 |
| verified | ImageIO 降采样、WebP 选路、预览合并、Mac 悬停焦点修正 | `e62dfd2` 代码、§12 格式/正文专项与本地面板回归；只代表相应样本及构建。 |
| 已实现，待扩大验证 | 唯一闲置任务、关闭订阅释放、WARP 回退及恢复、GitHub-only 打包 | 代码已推送。实际差距见 MAC-001、PERF-001/002/003、WIN-001/002、CI-002，不重复立项。 |
| 在途 / 阻塞 | 旧 SHA 的 CI queued；目标 2.1.5 还没有通过门禁、安装验收与公开发布 | 先更新 §15；没有证据表明有本地业务代码正在编辑，也没有正在执行的 Native Release。 |

## 19. 后续 AI 开发注意事项

1. 先读 [AGENTS.md](../AGENTS.md)、§1 和 §17 对应行。以当前 checkout、用户授权和目标平台为准；旧版贡献文档、README 发布稿、注释及上游版本不能代替 `git` / `gh` 核验。定位问题后再按下列命令取小范围证据。
2. Rust-First。Core 不依赖 GPUI/Tauri，OS 封装系统 API；应用通过 UI 层打开窗口并使用组件/主题。非激活窗口禁 `activate_window()`、`Window::resize()`、`toggle_fullscreen`、`focus: true`；Windows 自建平台。渲染、事件、后台线程均不能 panic。UI 变化须实际操作主路径与边界，双语同步。
3. 已发布数据契约必须有迁移策略。只新增 migration，不改已发 SQL、行尾策略或校验算法。`updated_at` 是内容复用时间，收藏/备注等不刷新。备份合并与覆盖分测，不在用户库演练。Windows 安装目录、注册表和 `/S /P /R /UPDATE /ARGS` 兼容契约不可破坏。
4. 只支持 macOS 与 Windows。发布配置下限 Mac 10.15（`packaging/macos/info-plist.json`）与 Windows 10 1803/build 17134（`S/bin/pack.rs`），不等于每个系统都经真机验证。GPUI 精确钉版，补丁放 `third_party/gpui/patches/` 并登记 `upstream.json`，不能直接改单份副本。
5. 自测必须同时有 `KWIKPASTE_SELFTEST=1` 与 `--selftest-*`，用隔离数据根和内存剪贴板。不得使用真实剪贴板探针或上传原始日志、个人路径、配置和数据库。GUI 探针需解锁的专用测试桌面。本文为审计，不是发布授权。

**取证命令**（仓库根目录；先确认 remote，ID 用当前值替换）。

```sh
rg -n '^## |^### ' docs/AI_PROJECT_CONTEXT.md
sed -n '/^## 11\./,/^## 12\./p' docs/AI_PROJECT_CONTEXT.md
git status --porcelain=v2 --branch
git branch -vv
git remote -v
git fetch origin --tags
git ls-remote --symref origin HEAD 'refs/tags/*'
git rev-list --left-right --count HEAD...origin/main
git diff --cached --name-status
git diff --name-status
git ls-files --others --exclude-standard
git log --oneline lite-v2.1.3..HEAD
git diff --stat f86f3bb..HEAD
gh auth status
gh workflow list --all -R zhihengdu/KwikPaste
gh run list --limit 15 -R zhihengdu/KwikPaste
gh run view 52721586695 -R zhihengdu/KwikPaste --json status,conclusion,headSha,jobs,url
gh run view 52721586695 -R zhihengdu/KwikPaste --log-failed
gh api 'repos/zhihengdu/KwikPaste/actions/runs/52716748484/jobs?filter=all' --jq '.jobs[] | [.id,.name,.conclusion]'
gh api repos/zhihengdu/KwikPaste/check-runs/163168486324/annotations --jq '.[].message'
gh release list --limit 10 -R zhihengdu/KwikPaste
gh api repos/zhihengdu/KwikPaste/releases/latest --jq '{tag_name,published_at,assets:[.assets[]|[.name,.size,.browser_download_url]]}'
```

**按改动选验证**（以下是建议命令，并非本次执行记录）。根目录不加 `.cargo/config.toml`；格式化禁 `cargo fmt --all`。不要用会重建 vendor 的无 `--check` 命令做只读核查。

```sh
cargo fmt --check
cargo test --locked -p kwikpaste-core --lib clipboard::rules
cargo test --locked -p kwikpaste-core --lib runtime::tests
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --release -p kwikpaste-app
node scripts/ci/check-migration-parity.mjs
node scripts/ci/check-forbidden-deps.mjs
node scripts/ci/check-release-guards.mjs
node scripts/gpui/vendor.mjs gpui-pre-windows --check
```

性能回归见 [Mac/图片/SQL 合成步骤](PERFORMANCE_2.1.5.md) 和 [Windows 探针](WINDOWS_NO_GPU.md)。若仅更新文档，检查链接、表格、隐私、SHA、差异范围即可。不要自动执行发布脚本。

## 20. 文档维护规则

适用于 Codex、Claude Code、ChatGPT 和其他维护者。完成重要开发任务后，按变更**就地更新**；只补与判断有关的差异，不复制整份日志。

| 触发 | 更新位置和要求 |
| --- | --- |
| 新增/删除功能、修 Bug、重构、重要技术决策、兼容性变化 | 覆盖 §1–5 当前状态，补 §6 SHA/实际差异和 §14 决策依据；更新 §13 平台矩阵、§17 文件与符号。旧决策保留原因和替代时间。 |
| 新问题、修复或验证完成 | §11 先查 ID 防重，编号不复用；状态用 `confirmed`、`suspected`、`in-progress`、`partially-fixed`、`fixed-unverified`、`verified`、`deferred`、`rejected`。只有证据覆盖验收条件才关闭；移出 §16，连同原 ID 和证据转入 §18。重新按开放 ID 统计优先级及状态，声明待验证口径。 |
| 性能优化或拿到实测 | §12 按版本追加可比组，标提交/二进制、设备、系统、架构、构建、日期、数据量、轮次、采样口径、异常与来源。目标、估算、阶段版、正式版分列；保留反例。 |
| Actions 失败/恢复、Tag 或 Release 变化 | 刷新 §1、§2、§15、§18。用 `gh` 查实际 run/job、注解和重跑；区分草稿、正式、构建 artifact 和可下载附件，按 Tag 解引用核 SHA。不要随版本号提前把目标写成已发。 |
| 每次更新 | 写入前记录时间、Git 基准和工作树快照，覆盖 §7–10；补 §21 一行，含版本、最近变化、已解决/新增、下一步。审计基准用文档提交前 SHA 或独立业务 SHA。 |

有 dirty 文件时分别看 `git diff --cached`（HEAD→索引）、`git diff`（索引→工作树）和未跟踪清单。同路径分开列：路径、A/M/D/R、目的、函数与实际行为、功能或修复、完成度、测试、风险、提交条件和下一步。只写可公开摘要，排除本次文档；保留实验和用户编辑。发现本地未获准推送提交时，基于最新 Fork 默认分支独立 worktree 隔离文档。按路径暂存，必要时 `git commit --only -- docs/AI_PROJECT_CONTEXT.md AGENTS.md`（仅在索引也属本次时包含 AGENTS），核提交文件及父 SHA，普通推送 Fork `main`。禁止全量暂存、清用户索引、强推或推向上游。

## 21. 项目进度更新记录

| 更新时间（+08:00） | 业务基准 / 版本 | 最近修改 | 已解决 / 新增 | 下一步 |
| --- | --- | --- | --- | --- |
| 2026-12-31 09:42 | `40e059d` / Lite 2.1.5，Latest 2.1.3 | 首次建立上下文；核对 Fork 9 个提交、6 次运行、历史实测及三层 Git 快照。 | 既有 Windows lint 修复已核实；本轮未改业务。首录 16 个开放 ID，包括 MAC-001 和 CI-001。 | 先核 CI 容量、普通 release 回收路径和无 GPU 实测；按 §16 收尾。 |
