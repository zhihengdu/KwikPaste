# KwikPaste Lite 2.1.5 性能与验证记录

## 2026-12-31 · 离线版复核

Apple M2、16 GiB、macOS 15.7.7 (24G720)、Rust 1.96.0、arm64 Release 开发身份 `353195f`，二进制 SHA-256 `93110471712a15f21182be11829189ae73597e7678d232b8772a0927a8aec81d`。`macos-memory.sh` + `KWIKPASTE_PROBE_INFO=1`，独立目录、默认低资源和纯文本、内存剪贴板。**这不是正式包或用户库测量**。首帧是应用内触发至面板首帧；CPU 是 `ps %cpu` 快照，不能代替整个窗口的累计 CPU 差值。每格为 Physical Footprint / RSS（MiB），CPU、线程等见 [逐点 CSV](perf/2.1.5/macos-info.csv)。

| 合成数据 | 启动隐藏或灌库后 | 面板打开 | 隐藏 60 s | 120 s | 300 s | 首开 / 再开 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 空库 1 | 29.0 / 55.56 | 31.8 / 68.48 | 31.1 / 79.08¹ | 31.0 / 78.92 | 31.3 / 65.09¹ | 8.189 / 3.373 |
| 空库 2 | 27.7 / 54.61 | 30.6 / 67.59 | 30.1 / 77.91 | 30.0 / 77.81 | 30.3 / 49.94 | 7.155 / — |
| 10000 条纯文本 | 33.2 / 59.81 | 41.4 / 79.53 | 39.0 / 89.89 | 38.9 / 89.86 | 39.9 / 65.39 | 4.511 / 3.200 |

¹ 第一轮分别取 65/305 秒。两轮空库均有 `idle`、`deep_idle` 事件，分别约在隐藏 60.7/300.7 与 61.0/304.0 秒，API 均返回 0 字节。`b46e3d0` 确保回收不依赖 Debug 日志；不能据此宣称内存下降。万条在深闲置事件前已重新打开，300 秒仅是采样点。120/300 秒三组 CPU 快照均为 0.0%，线程 12–15；空库第 2 轮 60 秒 CPU 快照为 2.8%。空库 120/300 秒 Footprint 均未达 28/25 MiB 目标。

第一轮 100 次唤起收到 100 个独立首帧，P50/P95/max 1.791/5.054/6.335 ms；隐藏 65 秒后 Footprint 36.0 MiB、RSS 396.172 MiB、14 线程；再开关设置 20 次为 45.2/385.719 MiB。循环后 RSS 明显偏高，不能直接推断泄漏。补测期间有编译负载，第二轮 305 秒后锁屏，未继续交互，不将其计为第二个完整循环；混合库沿用下方历史组。三轮可重复性仍待专用解锁桌面复核。

`353195f` 合成 Core Release 基准（沿用已通过的原始输出，每格 100 次）：1 KiB、256 KiB、1 MiB、4 MiB 输入的指针均复用，仍保留 content/search_text 两个存储字段。1k/10k/50k 条 FTS P95 分别 0.275/0.413/1.522 ms，短词 LIKE 0.347/2.059/9.235 ms；深页和写入见 [P50/P95/max](perf/2.1.5/core-search.csv)。没有以此改写 SQL 或宣称短词性能与库大小无关。

## 2026-12-30 · 历史对照环境与数据边界

2026-12-30，macOS 15.7.7 (24G720)、Apple M2、16 GiB RAM、原生 arm64、Rust 1.96.0。使用 release 构建、默认低资源模式、独立 SQLite / 资源目录和内存剪贴板，不接触系统剪贴板与用户历史。所有内容为合成数据。

2.1.4 基线为 `ca582cf4c60356b3f7c50e0a21786456de0bce40`。为避免改 HOME，基线仅加与 2.1.5 相同的双重 selftest 数据目录注入，未修改业务或渲染逻辑；该探针二进制 SHA-256 为 `92f7ca5e019edd1f282cb6b6afb37a0f620a619a5db7b47226101bebe8fd7d0a`。这不是官方已发布 2.1.4 安装包。

Physical Footprint 来自 `vmmap -summary`；RSS 来自 `ps`，图片峰值 RSS 来自独立进程的 `/usr/bin/time -l`。这些口径不能混用或相加。首帧计时是触发进入应用后至根视图帧，包含原生 show 中发生的帧，不包含所有异步图片就绪和显示器实际呈现。

面板对照使用 2.1.5 性能阶段二进制 `d113f19ef4ec5f4ec94836200b35848b12bd845625dbbc2f05a4b3cf84310c7c`；后续界面回归发现并修复了基线同样存在的 macOS 悬停预览 key window 问题。该修复未改变解码、缓存或闲置策略，最终二进制另跑界面与资源回归；这里仍明确保留测量构建身份。

当日阶段构建的 SHA-256 为 `86775c4163581378c3f5e67b0cd0a466f819dcd0458676ab0c040d196bf5483f`，对应应用代码提交 `e62dfd2ffe3b08609a2e821dda86ccb8acc23457`。隔离目录下 smoke、偏好设置与面板交互回归均通过，面板 90 项通过、0 失败。workspace 测试通过，其中 App 211 项、Core 470 项（另 5 项默认忽略）；clippy 与 release 编译通过。该本地测试身份二进制仍不等于 CI 的正式身份安装包。

本地正式身份的 Apple Silicon 打包额外验证了应用包严格 codesign 校验、版本 / 内容契约和 DMG 校验和。发现 Tauri 的 `--no-sign` 同时跳过应用签名后，普通 GitHub 发布改为单独关闭更新器签名产物、保留 ad-hoc 应用签名，应用归档在签名校验后生成；未使用 Apple Developer 证书或公证。Windows CI 的首次检查还暴露了 macOS 深闲置尾部在 Windows 条件编译下的无用 return，已将整段深闲置计时限定为 macOS。

## 面板实测与限制

以下各取一个完整采样轮次，是探索性对照，不能推导稳定的系统级收益。基线隐藏 / 唤起数据在首轮探针的偏好设置控制命令失败前已采集完成，偏好循环另起独立进程重跑。早期部分采样期间还运行过编译，系统压力不完全相同。

| 场景 | 2.1.4 Footprint MiB | 2.1.5 Footprint MiB | 变化 |
| --- | ---: | ---: | ---: |
| 冷启动隐藏 | 33.6 | 30.3 | -9.8% |
| 面板打开 | 33.6 | 33.1 | -1.5% |
| 隐藏约 10 s | 37.0 | 33.2 | -10.3% |
| 隐藏约 30 s | 36.7 | 32.9 | -10.4% |
| 隐藏约 60 s | 36.0 | 32.9 | -8.6% |
| 隐藏约 120 s | 36.0 | 32.1 | -10.8% |
| 隐藏约 300 s | 35.9 | 32.1 | -10.6% |
| 100 次唤起后隐藏 32 s | 37.5 | 39.6 | +5.6% |
| 独立进程开关设置 20 次后隐藏 65 s | 40.1 | 43.4 | +8.2% |

100 次唤起均收到首帧，P50 1.872 → 1.820 ms，P95 4.267 → 4.860 ms。每组只有 100 次和一轮，不声称尾延迟改善。偏好设置循环收到各 20 次打开和关闭事件。设置循环后资源高于基线，尚不能证明是持续泄漏或稳定差异；不把它隐藏在平均值中。

循环后 32 s 的 2.1.5 数字采于本版 60 s 闲置回收前，而基线在 30 s 已回收；该行保留的是短期实际占用。设置循环已统一等 65 s 后另测。探针最初的整秒计时可能在目标秒数前不足 1 s 采样，60 s 恰处于定时器边界；脚本已补一秒余量，之后回收状态以超过 60 s 的样本复核。300 s 没有观察到相对 120 s 的进一步下降，未达 28 / 25 MiB 内存目标。

完整区分 RSS、Footprint 与线程数的数据见 [macos-memory.csv](perf/2.1.5/macos-memory.csv)。测试目录和日志未作为用户数据提交。

当日阶段二进制另用超过回收边界的 65 s 采样补测，各一轮、全新进程。1000 条混合数据从面板打开的 58.9 MiB Footprint 降至隐藏后的 33.8 MiB；10000 条纯文本从 40.6 MiB 变为 42.0 MiB。两者隐藏后的 RSS 分别为 158.062 和 92.875 MiB，线程数分别为 14 和 15。这是不同合成场景的资源回归，不能当作同条件版本收益；未达到预设内存目标。

## 图片：按格式选择路径

对照相同合成文件，640×480 Contain 目标，每个文件、后端独立新进程测 3 次，取中位数。旧路径是完整 Rust 解码、Triangle 缩放并转换 BGRA；新路径是 ImageIO thumbnail + 直接绘制目标 BGRA。测试覆盖 1920×1080、3840×2160、6000×4000、8000×6000、64×8000、JPEG / PNG / WebP 与透明 PNG。方向另用 8 种 EXIF 自动测试核对；损坏及异常尺寸须安全拒绝。

| 合成文件 | Rust 耗时 ms | 新路径耗时 ms | Rust 峰值 RSS MiB | 新路径峰值 RSS MiB | 新路径 |
| --- | ---: | ---: | ---: | ---: | --- |
| 1920x1080.jpg | 23.497 | 9.201 | 22.469 | 10.672 | ImageIO |
| 3840x2160.jpg | 62.676 | 15.836 | 51.609 | 11.516 | ImageIO |
| 6000x4000.jpg | 175.327 | 25.703 | 116.719 | 14.328 | ImageIO |
| 8000x6000.jpg | 352.19 | 44.451 | 207.922 | 17.984 | ImageIO |
| 8000x6000.png | 604.019 | 747.058 | 247.141 | 72.875 | ImageIO |
| 8000x6000.webp | 750.949 | 747.602 | 246.812 | 246.828 | rust |
| transparent.png | 21.679 | 23.02 | 23.719 | 14.469 | ImageIO |
| 64x8000.png | 6.401 | 18.506 | 6.672 | 7.344 | ImageIO |

完整逐文件数据见 [image-decode.csv](perf/2.1.5/image-decode.csv)；72 组正文数据见 [large-text.csv](perf/2.1.5/large-text.csv)。

ImageIO 的 WebP 在该系统上速度更快但峰值 RSS 更高：8000×6000 原始对照为 Rust 246.8 MiB、ImageIO 374.9 MiB。因此生产路径明确保留 WebP 的受限 Rust 解码，不能把直接 ImageIO WebP 的耗时算作本版收益。PNG 降低内存但可能更慢，长窄图的固定原生开销也可能占优。原图不重编码或降质；Rust 与 Windows WIC 兼容路径保留。

源与目标均验证尺寸和分配限额。ImageIO 关闭非必要源缓存，保留 EXIF 变换，使用 sRGB 和透明通道；CF、CGImage、CGContext 有 RAII 生命周期，后台处于 autoreleasepool。API 与编解码器内部仍可能有临时分配，不能声称所有格式都实现恒定内存。

## 大文本与数据库

真实 Core / sqlx 调用链测试了 Vue、JavaScript、TypeScript、HTML、CSS、SQL、Java、JSON、XML、日志、中文与超长单行，共 12 类 × 6 档尺寸。每格是 12 类各一次探索性样本的中位数；未用它建立稳定尾延迟结论。正文完整读取与预览结果均作一致性断言，截断只发生在合成夹具构造的 UTF-8 边界。

| 正文大小 | 列表查询 ms | 旧双查询预览 ms | 合并预览 ms | 预览变化 |
| --- | ---: | ---: | ---: | ---: |
| 1 KiB | 0.220 | 0.213 | 0.256 | +19.9% |
| 10 KiB | 0.144 | 0.376 | 0.497 | +32.4% |
| 100 KiB | 0.146 | 0.543 | 0.822 | +51.1% |
| 1 MiB | 0.191 | 1.774 | 1.538 | -13.3% |
| 5 MiB | 1.459 | 8.364 | 6.117 | -26.9% |
| 10 MiB | 3.026 | 14.973 | 11.983 | -20.0% |

小样本下小正文没有稳定耗时收益；修改的确定效果是由两次完整正文读取改为一次，并将非脱敏正文移入预览载荷，减少长期副本。规则与搜索继续使用完整正文；列表原本就通过摘要、裁剪 SELECT 和来源应用 LEFT JOIN 避免加载正文及图标 N+1，本版沿用。

SQLite 仍使用既有连接池和 WAL，不调整生产缓存、不新增定期 VACUUM、不改 schema / 已发布 migration。可重建读取的调用方丢弃后会取消其 Tokio 任务，已进入 SQLite 工作线程的操作不承诺立即中断；不对共用连接调用 interrupt，写入不随 UI 生命周期取消。

`sqlite-read.py` 从 Rust 的 `LIST_SELECT_ITEM` 读取真实列表投影，在 10000 条隔离合成记录上复现来源 LEFT JOIN、首页、深页及 FTS。以下是 Python SQLite 3.43.2 的探针结果，不能替代应用链接的 SQLite / sqlx 端到端延迟。

| 探针缓存设置 | 首页 µs | 深页 µs | FTS µs |
| --- | ---: | ---: | ---: |
| SQLite 默认 | 57.4 | 424.1 | 10062.1 |
| 1024 KiB | 57.1 | 621.0 | 10873.9 |
| 512 KiB | 57.1 | 620.7 | 10841.5 |

`EXPLAIN QUERY PLAN` 显示首页使用手动排序索引，来源通过主键 LEFT JOIN；深页先走覆盖索引再按本页 rowid 回表；FTS 使用虚表索引，最终排序需要临时 B-tree。缩小缓存没有带来稳定改善，因此生产缓存保持原值。

## 后台任务和休眠取舍

- 图片缓存同 key 请求去重，列表 / 图标 / 原图预览共享一个 UI 解码许可，等到许可后重查任务票据。每缓存最多 8 个未完成请求；磁盘缩略图另有串行许可，实际阻塞解码结束才归还。
- 分页最多保留一次替换与两页合并，缩略图路径最多 8 个 pending；隐藏后取消读取及预览定时器。结果按代次和独立票据核验，取消后的旧结果不能覆盖新条目。来源注册表最多缓存 1024 项，完整来源仍在数据库。
- Active 显示；Hidden 即时清图片与行缓存；Idle 约 60 秒归还安全空闲资源；DeepIdle 约 300 秒再尝试归还 macOS 空闲堆页。唯一休眠任务在唤起时取消，剪贴板监听和写入持续工作。
- 方案 A 保留整个面板，唤起路径最稳定；本版采用 A 并配合方案 B 可公开安全释放的缓存，不释放仍被字体 / 图形设备持有的资源。方案 C 销毁重建可能改变 Windows 非激活句柄、焦点和粘贴目标，尚无可证明净收益的对照，不默认开启。没有将未实施的三方案完整实验写成实测。

## 轻量收录与后台耗电

新安装/重置关闭图片、富文本和来源图标。旧配置缺字段时自动补 `keepRichText=true`、`showSourceIcons=true`，复用现有 image 开关；中英设置页同步。关闭图片提前跳过读取及嵌入图片转换，保留旧历史和可用文本；关闭富文本不读取 HTML / RTF；关闭来源图标跳过提取、转换、缓存和显示，保留名称与筛选。历史图标字段不会被空值抹掉，重新开启允许补取。

macOS 沿用 changeCount 变化检测和现有轮询间隔，无变化不重复读取载荷；回调加 autoreleasepool，在获取应用与光标前拒绝相同序号。Windows 沿用事件监听和有限读取重试，不新增忙等待线程。不合并不同序号的正常重复复制，不改隐私过滤规则。

## Windows 验证范围

2.1.5 的 Windows x64 / ARM64 正式包在 macOS 上交叉编译，验证了 PE、安装器载荷、便携 ZIP 和迁移校验和，未在 Windows 真机安装或运行。此后改用[本地构建与手动发布](LOCAL_RELEASE.md)。

[历史 Native CI 52897639590](https://github.com/zhihengdu/KwikPaste/actions/runs/52897639590) 第一次运行使用 `e92aa45`，Windows 双架构开发构建、冒烟、安装包任务成功，但 x64 Core 的 `clipboard::read::tests::html_temp_images_are_embedded` 失败（480 通过、1 失败、6 忽略）。Mac Intel 构建及核心测试通过，Apple Silicon 构建取消。不能把这些结果记为正式包实装通过。

Basic Display Adapter、无 vGPU 虚拟机、RDP、真实 Device Removed / Reset、多屏高 DPI、锁屏恢复、1 小时闲置与系统压力恢复均未逐一真机验证。WARP 故障注入和 hosted runner 结果只覆盖其测试环境。软件渲染使用及限制见 [WINDOWS_NO_GPU.md](WINDOWS_NO_GPU.md)。

Mac 隐藏 120 秒 Footprint ≤28 MiB、深闲置 ≤25 MiB、首帧 P95 ≤30 ms，以及 Windows 单核空闲 CPU ≤0.5%、首帧 P95 ≤100 ms，均为目标；不能以目标替代实测。

## 复现

```sh
cargo build --locked --release -p kwikpaste-app
ROUNDS=1 CYCLES=100 PREF_CYCLES=20 bash scripts/perf/macos-memory.sh target/release/KwikPaste
RECORDS=1000 ROUNDS=1 TIMES='10 65' bash scripts/perf/macos-memory.sh target/release/KwikPaste
KWIKPASTE_PROBE_TEXT_ONLY=1 RECORDS=10000 ROUNDS=1 TIMES='10 65' bash scripts/perf/macos-memory.sh target/release/KwikPaste
cargo test --locked --release -p kwikpaste-core --lib profile_large_text -- --ignored --nocapture
cargo build --locked --release -p kwikpaste-core --example thumbnail_probe
KWIKPASTE_SELFTEST=1 target/release/examples/thumbnail_probe --selftest-image-decode generate /tmp/kwikpaste-image-fixtures-new
python3 scripts/perf/image-decode.py target/release/examples/thumbnail_probe /tmp/kwikpaste-image-fixtures-new /tmp/kwikpaste-image-decode.csv
```

夹具生成器拒绝覆盖已有目录。GUI 探针要求解锁桌面，必须收到本进程的显示 / 隐藏事件才计入，设置命令明确交给平台自测主实例，避免误启第二个窗口。探针记录二进制哈希、统计口径和合成目录；不要上传包含真实用户内容的日志。
