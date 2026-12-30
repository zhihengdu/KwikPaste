# Lite 内存测试记录

## 2.1.5

本次版本的环境、可复现步骤、图片解码峰值 RSS、隐藏状态 Physical Footprint、文本和 SQLite 对照见 [PERFORMANCE_2.1.5.md](PERFORMANCE_2.1.5.md)。2.1.5 的探针使用双重 selftest 开关及独立数据根目录，不再替换 HOME。所有输入均为合成数据，不读取系统剪贴板。

2.1.5 使用 macOS ImageIO 降采样，限制多个 UI 缓存的总解码并发，取消过期分页、预览和排队缩略图；隐藏立即清理缓存，60 秒与 300 秒阶段只回收可安全重建的资源和空闲堆页，保留原生窗口与粘贴目标。没有用周期性强制工作集收缩制造收益。目标值与实测结果分别记录。

以下保留 2.1.4 研发阶段的原始测量，不能视为 2.1.5 的测试结果。

## Lite 2.1.4 历史记录（2026-12-30）

## 能证明什么

本机 macOS 15.7.7 (24G720)，原生 Apple Silicon arm64，非 Rosetta，Rust 1.96.0。初查没有正在运行的 KwikPaste，也未定位到 `/Applications` 中对应安装包，无法追溯活动监视器中的 72 MB 到某个版本、构建或内存列。下表是**独立的本机复现**，不能拆分原来那次 72 MB，也不能将其作为测量基数。

`cargo build --locked --release -p kwikpaste-app`，非正式身份，独立 HOME、SQLite 和内存剪贴板。比较 `fc90167`（SHA-256 前缀 `7239e692b49e`）与本轮实现图集和低资源策略后的 Release（`98d0386ef97a`），每组 3 轮新库，中位数，单位 MiB。后者是**阶段构建**，早于关闭订阅和延时任务修复。后续桌面锁定，出现 `key=false`、再唤起缺少首帧事件，已排除，未将该次较低数字算作优化。最终提交仍需在解锁桌面重跑。

| 场景 | 原 Physical Footprint | 阶段版 Physical Footprint | 原 RSS | 阶段版 RSS |
|---|---:|---:|---:|---:|
| 冷启动隐藏 | 33.2 | 29.6 | 63.14 | 62.95 |
| 面板打开 | 36.2 | 32.4 | 72.48 | 72.20 |
| 隐藏 10 s | 36.3 | 32.6 | 82.84 | 82.72 |
| 隐藏 30 s | 35.6 | 32.3 | 82.77 | 82.41 |
| 隐藏 60 s | 35.4 | 31.5 | 82.84 | 82.69 |
| 隐藏 120 s | 35.4 | 31.3 | 82.84 | 82.52 |

120 s 的 Footprint 降约 **11.6%**，未达 30%–50%。两组此时的 `ps` CPU 快照中位数均为 0.0%，线程数 15 → 13，子进程均为 0。面板二次唤起探针从触发到首帧的中位数 3.630 → 3.460 ms，三次均保持原前台应用；测的是根视图帧而非所有异步内容就绪或显示器呈现。三个样本不据此宣称尾延迟改善。

各取第一轮 60 s 的 `vmmap -summary`，IOAccelerator (graphics) dirty 从 8192 降至 4320 KiB，IOSurface 均为 6880 KiB，线程栈 dirty 从 608 到 544 KiB，mapped file 驻留约 13.7 MiB、dirty 为 0。原版 MALLOC dirty 约 11.6 MiB。最大可观察差异在图形分配，符合缩小初始图集的方向。不同统计口径不能直接相加；没有分配栈证据把堆细分为字体、业务、SQLite 和分配器保留量。未安装可用的 Instruments，部分 heap/leaks 受权限限制，未更改安全设置。未证实持续的堆泄漏。

另测合成 1000 条混合内容（111 张图片，其中 6 张 4K），经 Core 构造和落库，不是 OS 每次复制事件。原版单轮灌入后/打开/隐藏 60 s 为 60.9/64.9/38.3 MiB；阶段版 `dd9b0e389a9c` 三轮中位数 55.3/59.1/33.9 MiB。基线只有一次，不据此计算稳定收益。纯文本 1 万条已建库，交互轮次缺首帧，不算通过。

## 改动和取舍

- 保留不激活主面板及原生句柄，低资源模式延迟首查，隐藏后清行缓存、失效分页及缩略图请求、释放位图和来源图标。标准模式保留首页，默认每页 30 条。旧查询的结果被拒绝，不等于所有已经执行的 SQLite 操作都已中断。
- 设置、大图、编辑、引导窗原先每次开启都 detach 一个全局关闭观察器；现由窗口登记项持有订阅，关闭即释放。空闲延时任务只保留一个，再唤起时取消。未增加工作集收缩频率，未替换分配器。未完成销毁重建、空壳、保留视图三方案对照，不宣称已证明当前方案最优。
- Metal 初始图集边长 1024 → 512，可扩容。缩略图按目标 BGRA 预留量淘汰，每个缓存串行解码，低资源 2 MiB、标准 8 MiB 是软预算：当帧可见项不互相驱逐。该值不是进程内存或 GPU 硬上限。Windows 保留 WIC 路径；macOS 仍有完整解码后缩放路径，未实现所有格式的原生降采样。未降低原图质量或删除有效磁盘缩略图。
- Core 现有 Tokio 配置为 2 个 worker、最多 4 个 blocking 线程，SQLite 连接上限 3，WAL + Normal。未额外配置 mmap、statement cache 或每次收录执行数据库收缩。独立 Python SQLite 3.43.2 在上述合成库运行简化的只读 SQL，每组 3 次、每次预热后执行 30 遍。默认/1024/512 KiB 三种设置的首页均耗时中位数 2.179/2.722/2.717 ms，深页 1.773/2.008/2.003 ms，FTS 3.087/3.681/3.656 ms。不是 sqlx 连接池的直接测量，暂不调整生产缓存。
- Release 合成规则基准，三轮每轮 10000 次未命中，0/10/50/100 条自定义正则对应编译时间中位数 7/755/833/1573 µs，单次未命中均耗时中位数 10/1107/2528/4929 ns。非用户规则或内存测量。

## 复现

仅在专用、解锁的测试桌面依次运行。不要加 `--selftest-real-clipboard`。脚本输出临时目录，含二进制哈希、合成库、事件和每个阶段的 ps、线程、子进程、vmmap；`DIAG=1` 额外调用 top、footprint、sample、heap 和 leaks。不要上传原始日志。

```sh
cargo build --locked --release -p kwikpaste-app
exe="${CARGO_TARGET_DIR:-target}/release/KwikPaste"
DIAG=1 scripts/perf/macos-memory.sh "$exe"
STANDARD=1 scripts/perf/macos-memory.sh "$exe"
RECORDS=1000 scripts/perf/macos-memory.sh "$exe"
KWIKPASTE_PROBE_TEXT_ONLY=1 RECORDS=10000 CYCLES=100 scripts/perf/macos-memory.sh "$exe"
KWIKPASTE_PROBE_TEXT_ONLY=1 RECORDS=1000 PREF_CYCLES=20 scripts/perf/macos-memory.sh "$exe"
KWIKPASTE_PROBE_LARGE=1 RECORDS=30 scripts/perf/macos-memory.sh "$exe"
python3 scripts/perf/sqlite-read.py /path/to/kwikpaste-perf.XXXXXX/1
cargo test --locked --release -p kwikpaste-core --lib profile_lite_rules -- --ignored --nocapture
```

默认 `ROUNDS=3`、`TIMES='10 30 60 120 300'`。取事件日志 `shown` 中相同轮次的二次唤起；100 次循环另报 P95，缺事件时该轮无效。观察 `list_hidden` 的行数及图片预留量。尚待完成 300 秒、1 小时、反复窗口、真实多屏/高 DPI、原图预览峰值、锁屏恢复和系统内存压力回收验证。Windows 使用独立的 [WARP 验收流程](WINDOWS_NO_GPU.md)。
