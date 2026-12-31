# KwikPaste Lite 2.1.5 开发接力

先读 `AGENTS.md`、`docs/AI_PROJECT_CONTEXT.md`、本文，再核 Git 三层差异、origin、gh headSha/jobs、Tag/Release。勿重做已完成任务、重复触发或重复发布。时间默认 2026-12-31 上海（CI 为 UTC）。

**目标**：彻底离线、程序员文本优先、断网无 GPU Windows 核心场景、保留 macOS；代码、测试、性能证据、双语说明、分阶段提交和推送。维护者已改为本地构建并手动提交草稿，以下日志中旧 CI 要求只作历史记录，不再触发。保留监听、编号/代码/文本/规则、FTS、去重、分组/备注/收藏/置顶、快捷键与普通/纯文本粘贴、托盘/自启、本地配置/库/备份、可选图片富文本图标、双平台安装与便携。不得改已发布 migration、安装/卸载交接、签名安全、数据路径和既有有效配置；不清旧历史、不合上游、不接触真实库/剪贴板或网络安全设置。只推 Fork `zhihengdu/KwikPaste` 的 `main`，不强推不移 Tag，不以单平台代替总门禁。仅隔离自测和合成数据，缺实测要明示。

**起点** `a9ec1596f4ba490bd75341006afcd4a38e24c201`，业务 `40e059d4ddab57d41c6ddf37bb60f08e6c116891`。main 与 origin/main 相同，未推送、暂存、未暂存和未跟踪均 0。首次读取六份必读文档，原无进度文件。Git status/remote/branch/log/diff/ls-files、fetch --tags、gh auth/workflow/run/release 均已核。旧 Native CI `52721586695` 40e059d failure（Windows Check+双 Build 成功，Mac cancelled，冒烟跳过），`52716748484` 323fa0afac053d60de9f9296015bf0d12decdd4f queued；均非本轮。仅 lite-v2.1.3 正式，2.1.5 无 Tag/草稿。

|ID|优先级|状态|交付/待做|
|---|---|---|---|
|CTX-001|P0|DONE|恢复上下文并建立接力|
|OFFLINE-001|P0|DONE|删除生产联网服务、调用、设置/UI，保留安装迁移|
|OFFLINE-002|P0|DONE|审计四目标和残留，生产依赖守卫|
|DEV-001|P1|DONE|新装纯文本、旧值兼容、读取源头验证|
|DEV-002|P1|DONE|规则矩阵、补缺、敏感保护和提示|
|RULE-001|P1|DONE|匹配预算、超限决策与测试一致性|
|WIN-002|P1|COMMITTED|实际渲染器与恢复诊断|
|WIN-001|P1|COMMITTED|软件渲染成本、恢复、焦点与探针|
|MAC-001|P1|DONE|Info/Debug 下 60/300 秒回收与取消|
|CLIP-001|P2|DONE|先测纯文本副本再优化|
|DB-001|P2|DONE|release 1k/10k/50k 搜索与写入|
|PERF-001|P1|PARTIAL|循环窗口、空库、混合库资源|
|PERF-002|P1|PARTIAL|空闲任务/CPU/唤醒|
|PERF-003|P2|PARTIAL|隐藏取消及读取范围复核|
|DATA-001|P0|DONE|合成旧配置/历史/备份恢复回归|
|CI-001|P0|PARTIAL|已停用 Actions 构建，正式包实机验收待补|
|OFFLINE-003|P1|IN_PROGRESS|Windows 离线探针及断网实测边界|
|DOC-001|P1|DONE|上下文、README、双语版本/性能与验收文档|
|CI-002|P2|DONE|两架构 Mac DMG、归档与严格签名已核，未公证|
|CLIP-002|P2|TODO|复测 Windows HTML 临时图片内嵌失败|
|RELEASE-001|P1|PARTIAL|同一草稿 9 个附件及说明已核，待维护者手动确认公开|

## 事件日志（最后条目为当前阶段和最近更新；未另记的状态沿用上条）

- 09:58 CTX-001 完成；开始 OFFLINE-001/002。最近提交为起点，无本轮运行。仅新增本文，索引空。下一步搜索 crates、核对 updater 与安装边界，跑 cargo tree、check/test。尚无失败方案；Mac runner 容量、真实离线及 WARP 均待验。
- 10:04 初次 cargo tree 未找到 cargo，改用 `source ~/.cargo/env`（Rust 1.96.0）。已保存四目标 production-identity normal 树到临时目录。定位 Updater::new 的 client、start 公告、feedback 直连和独立用户界面。GPUI 默认 NullHttpClient，不注入客户端。
- 10:05 OFFLINE-001 IMPLEMENTED：改 Cargo.toml/lock、app main/platform/preferences/clipboard/selftest/locales、Core settings/i18n/runtime、updater 和 native-ci/release；删除联网及宿主，安装交接/签名/清单只保留本地契约测试与 setup。cargo check --offline --workspace --all-targets 首次失败：verify 测试还引用 e2e-overrides，去掉无效覆盖检查，保留生产公钥校验。
- 10:07 Clippy 报 updater test-only 的未用在线检测方法，删除判定入口和写入探测，恢复独立签名文件名回归。
- 10:08 cargo test --locked --workspace 通过。第二次 clippy 有 header 徽标移除后的未用 import/token；一并清 Windows 安装进度窗的无效分支。
- 10:11 check-forbidden-deps 初次源码扫描误报 KWIKPASTE_UPDATE_GOLDEN（测试夹具），改精确匹配联网端点变量。重跑四目标 normal/build/dev 及调用守卫、migration-parity、release-guards、release-config、UI boundaries、fmt --check、cargo check --locked、clippy --locked --workspace --all-targets -- -D warnings 均通过。旧在线 e2e workflow 和脚本随网络驱动退役，保留签名、交接和安装回归，待加本地安装/便携 CI。OFFLINE-001/002 准备提交；改动限 Cargo、crates、两份 native workflow 及旧 e2e、依赖守卫和本文。按阶段本地提交，合并推送以免同 ref 自动取消。
- 10:11 首次提交 hook 缺 cargo PATH，未提交；加载 ~/.cargo/env 后重新执行正常 hooks。
- 10:12 2de0e39 已提交未推送，提交后工作树和索引干净。开始 DEV-001/002、RULE-001、DATA-001。矩阵：已覆盖 Text 中英文、Digits/Mixed/UserId（含短横线订单业务编号）、UUID、Commit、URL/IP、双平台路径、JSON/SQL/Command/Stack/Log、Code；核实 Code 语言样例，补分支/端口/配置/正则及语言缺口。预算需区分禁用/无效/未执行，优先保护。
- 10:18 DEV-001 新装/重置与旧缺省分离，reader 纯文本早退、watcher 跳过截图归属、混合 seed 显式启用后还原。cargo test --locked -p kwikpaste-core 首轮 30 失败：备份夹具及图片/富文本测试依赖旧默认，显式构造启用媒体的旧配置；保留空白安装独立回归。
- 10:19 第二轮剩 3 个手动图片/旧版 EcoPaste 备份目标夹具未开启媒体，已补；一次性纯文本粘贴改为只请求 Text。开始 CLIP-001/DB-001：用 release 查看三份实际 String 的容量和指针、搜索/写入分位，未改所有权。
- 10:21 DEV-001 修订后 cargo test --locked -p kwikpaste-core 通过（含新装、旧配置和备份），继续规则预算。
- 10:27 DEV-002/RULE-001 IMPLEMENTED：追加 5 项（分支、端口、配置、正则特征、相对路径）；统一 capture 与测试，超限/执行失败时未解决的排除和敏感规则拒收，纯文本模拟上限 10 MiB，原 13 个规则测试通过。release profile_text_buffers 测到 1 KiB/256 KiB/1 MiB/4 MiB 均有三个同容量缓冲，均未复用。补边界与敏感 FTS 回归，复核路径存在性隐式网络风险。
- 10:31 workspace 测试发现 CoreSource UI 合成库也需显式开启媒体（缺 image record）；clippy 已通过。修复该夹具并复测。
- 10:33 cargo test --locked --workspace 再跑通过 App 203/Core 471（6 ignored，含新探针）及旧数据/备份契约。补了大文本前等后、UTF-8、长 JSON/日志/单行代码、10 MiB、禁用及无效、优先级、拒收与搜索回归；路径子类型改纯语法，不对任意路径做 exists；富文本内嵌先限临时目录。准备第二提交（app 规则 UI、本地化及自测，core clipboard/settings、夹具与回归）；bench.rs 留下一阶段。
- 10:36 3f5c67e 已提交未推送，索引空，bench.rs 未暂存。开始 WIN-001/002、MAC-001、PERF-001/002/003。GPUI 已导出 software_renderer 和 device_loss_status，有界 8 次；沿用原接口，避免 vendor 变更。
- 10:40 app platform/{mod,watchdog,trim}、selftest：初始化/恢复真实后端分状态日志、WARP 切换后沿用低资源材质、主视图降低阴影；Mac 60/300 先回收并独立记录自测字节，增加 Info 探针。现有 GPUI 19 补丁 vendor --check 通过，无 vendor 变更。macOS clippy 通过；Windows cfg 待 CI。准备平台提交。
- 10:41 b46e3d0 已提交，3 个本地提交未推送，索引空、bench.rs 未暂存。继续 CLIP-001/DB-001，保留借用接口与数据库双列，转移 watcher/手动读取持有的文本。
- 10:46 接力核对 main +3，索引空；CLIP-001/DB-001 修改 core bench/clipboard/{ingest,watcher,mod}/ops/items 和本文。cargo test --locked --workspace 通过，cargo test --locked --release -p kwikpaste-core --lib -- --ignored --nocapture --test-threads=1 bench::lite_benchmark bench::profile_text_buffers 两项通过，1 KiB 至 4 MiB 输入转移后 reused=true，50k 记录 FTS/短词 P95 分别 1.522/9.235 ms。准备提交。旧本地二进制 15611040 字节，SHA256 70b3130c8e30c839d076302d0dc235acb0fcc5a35a289ef4d227a3bf924560e6，非已核 SHA 的正式包。
- 10:47 353195f 提交后工作区索引空，4 个提交待推送。开始 CI-001/OFFLINE-003：拆 Windows/macOS job、保留完整发布门禁，补 WARP 日志/安装便携/隔离离线探针。并行开始 cargo build --locked --release -p kwikpaste-app。
- 10:51 353195f macOS arm64 Release 编译通过（15056048 B，SHA256 93110471712a15f21182be11829189ae73597e7678d232b8772a0927a8aec81d），开始隔离 Info 空库 65/120/305 s 及 100/20 次循环。两个 workflow 已分平台保留发布全依赖，actionlint 首次报 native-release 原有 4 个 ShellCheck 告警，待修。
- 10:54 OFFLINE-003 新合成端到端 ops::tests::offline_programmer_workflow 首次失败：历史原文末尾 LF 在纯文本粘贴被 trim_end 去掉。修正列表和全局纯文本写回，保留既有单行 CRLF 表格粘贴契约；多行原样。
- 10:56 cargo fmt 首次拒绝 Core 的 2024 let chain，改用 Option::filter，不变更 edition。
- 11:35 续接 429：main 353195f7fa479699ca6f557d0540c82af5af6798，原 +4/-0，已 push origin main 并核远端；索引空，8 个 M 详见上下文 §9，非本轮修改 0。gh 已认证，Fork ADMIN，仅 2.1.3 已发，旧运行无本轮 SHA。6 个成员均 2.1.5。复验四目标生产树 Win 438/438、Mac x64 489/arm64 488，无 updater/reqwest/hyper/native-tls；NullHttpClient 未替换，五个迁移和 release/配置/UI 守卫通过。恢复了上一轮空库 Info 1 轮与基准原始结果，仅补跑缺失组。纯文本 LF 修复后离线整链路回归通过。下一步补离线探针和实装、同 SHA 门禁。
- 11:37 DEV / RULE / DATA 回归：全 core 首次 471 通过、1 失败（旧富文本编辑断言要求删尾空格），修正为要求保留；单行表格仅剥末尾 CRLF，保留空单元格和普通单行换行。复跑 cargo test --locked -p kwikpaste-core 通过（472 + 集成测试，6 ignored）。普通/中文、用户编号和短横线、代码/JSON/SQL/日志、规则启停与 Include/Ignore/Sensitive、大小边界、纯文本回写、去重、FTS、备份清理再启动均通过；没有重跑已成功的 release 基准。
- 11:48 45431f0 本地 core 修复已推送；353195f、45431f0 均未见自动 CI。CI-001/OFFLINE-003：分开 build-windows/build-macos，保留四构建/四冒烟和 Release 全依赖；旧 macOS 15 两池连续未分配，按 runner-images 支持列表换原生 macos-26 和 macos-26-intel，不改变目标或最低 OS。复用同一二进制，增加硬件禁止回退、实际 WARP 日志、设备恢复结果、安装重装卸载和便携探针。tools/platform-probes/offline.ps1 与 app selftest/platform/{instance,probe,seed} 使用空目录、MemoryClipboard、干扰项、FTS、原文回写、重启、隐藏帧、端点采样；-RequireDisconnected 仅检查已隔离 VM，不更改网络。Mac Release 双进程 capture/reopen 通过，PowerShell 语法检查、actionlint、fmt/check、workspace test（823 通过，7 ignored）/clippy、Release build 通过。Mac 补测万条完成，空库第二轮 305 s 后锁屏，脚本自行停止，未绕过锁屏；下一步整理实测、打包检查、最终 SHA CI。
- 11:55 8e1fdf7df216db30177304f237c5084ff908d877 已推送，无同 SHA 自动运行。PERF 采样：353195f Info 100/100 首帧 P95 5.054 ms；空库 120/305 s 31.0/31.3 MiB，两轮证实 60/300 回收均调用但返回 0；万条文本 120/300 s 38.9/39.9 MiB。空库第 2 轮锁屏前有 305 s，之后未交互，混合库沿用旧测。CSV 和限制见 PERFORMANCE_2.1.5.md。Mac production-identity 编译通过。Finder 布局 AppleEvent -1712，换 CI=true 非交互打包成功；发现 ad-hoc 的 # designated 行与原 release grep 不符，Lite 改为严验 Signature=adhoc、DMG 校验、解包严格验签和 cmp，证书分支不变。隔离重放工作流检查和 check-native-artifacts 均通过。
- 11:57 b9167ec 中英说明、两份 CSV、Lite 非交互打包校验已推送。接力补全 §5/11/12/15/18 现状（长行脚本首次解析错误，已改为按 UTF-8 读入，索引空）。下一步核最终 headSha，如无运行则 gh workflow run native-ci.yml --ref main；全绿前不触发 publish_lite。
- 15:31 构建 SHA `e92aa45146a2f9aae6f01d94a823f722f04c6986`，`dist/lite-v2.1.5/` 共 8 包和校验文件；macOS 两架构签名通过。Windows 两个架构均为交叉构建，未做正式包实装。旧 Native CI 52897639590 首次运行 Windows Core 的 `html_temp_images_are_embedded` 失败，Apple Silicon 构建取消。
- 16:09 用户改用本地发布。`ab10ada` 已推送，停用并移除五条构建工作流，未触发新构建。52716748484 已取消，52897639590 重跑 queued、无 job，取消返回 409。保留历史，勿重启或删除。已更新原草稿 505062531 的目标、标题及说明，9 个附件回下载字节相同，未创建实际标签或改变 Latest。后续按 [本地发布步骤](LOCAL_RELEASE.md) 操作，先复核 Windows 实机和 CLIP-002；由维护者手动公开。
- 16:14 `ab10ada` 新脚本已在独立目录实际构建 Apple Silicon / Intel 两套包，DMG、架构及归档签名通过，未替换 `e92aa45` 草稿附件。Windows 新入口未在 Windows 上运行。发布脚本 18 项本地与模拟 GitHub 场景通过，真实草稿再次核对无变更。
