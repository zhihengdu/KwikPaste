# Windows 无 GPU：2.1.5 的 D3D11 / WARP 支持

完全退出已有实例后再执行，第二实例只转交命令，不能替换正在使用的设备。

```powershell
.\KwikPaste.exe --renderer=auto
.\KwikPaste.exe --renderer=hardware
.\KwikPaste.exe --renderer=software
```

命令行覆盖通用设置的渲染选项，启动 GPUI 前生效。`auto` 优先枚举非软件适配器，包括集显；硬件设备创建或能力检查不通过则尝试 WARP。`hardware` 禁止回退，`software` 跳过硬件枚举。安装界面 `--setup` 也使用自动策略，无需拆分安装包。WARP 仍需系统 Direct3D 运行时与可用的桌面会话。

`gpui-pre-windows` 补丁 0017/0018/0019：显式适配器配 `UNKNOWN`，WARP 使用空适配器和 `D3D_DRIVER_TYPE_WARP`，通过设备查询实际适配器。检查 FL 11.1/11.0/10.1 和结构缓冲区能力；选中硬件前实际创建交换链、全局资源和着色器管线，失败后继续尝试其他适配器，auto 最后尝试 WARP。应用日志记录 `requested_renderer`、`actual_renderer`、`software_renderer`、`fallback_reason`、`device_recovery_result` 和恢复计数。无需打开 GPUI 的 Info 日志。

设备恢复中硬件失败时，auto 的下一次尝试可转 WARP，同时切换到 HWND 交换链。恢复最多执行既有的 8 次退避计划，耗尽后暂停，等待明确唤醒/重新检测或由看门狗有序重启；不无限忙重试。hardware 模式仍不自动改为软件。

WARP 使用较小初始图集、低资源效果、可见区分页及共享图片解码许可；隐藏窗口清理缓存并停止无效预取。窗口仍按需绘制，隐藏的原生窗口被排除在渲染集合外。锁屏、设备丢失和显示器恢复沿用既有通知与看门狗处理。

## 验证范围

开发机为 macOS，不能本地运行 Windows 安装包。Native CI 保留四架构构建及原有 WARP 自测，要求显式 software 和模拟无硬件 auto 两条路径均报告软件设备并真正出帧。x64 还执行面板不抢焦点断言、software 设备恢复故障注入、三阶段空闲 CPU 采样及 1000 条混合数据的隐藏资源探针，结果作为 `panel-invariants-x86_64-pc-windows-msvc` artifact 保存。最终运行链接与实测见 [PERFORMANCE_2.1.5.md](PERFORMANCE_2.1.5.md)。

CI 不替代真机验证：未在真实 Basic Display Adapter、完全无 vGPU 虚拟机、RDP 会话、物理 Device Removed/Reset、多屏高 DPI 和反复锁屏环境逐一验证，也没有据此承诺所有驱动均可恢复。

在专用 Windows 测试桌面、无其它实例时执行：

```powershell
$exe = 'target\x86_64-pc-windows-msvc\release\KwikPaste.exe'
1..3 | ForEach-Object {
  powershell -NoProfile -STA -File tools\platform-probes\memory.ps1 -Exe $exe -Renderer software -Records 1000 -HiddenSeconds 120
}
```

探针使用专属自测目录并会清空该目录，测量期间会驱动测试桌面。分别用 `auto`、`hardware` 重跑，核对实际设备日志。CSV 记录总工作集、私有工作集、Private Bytes（MiB）和进程累计 CPU 秒数。相邻样本 CPU 秒差除以墙钟秒差乘 100 得单核百分比。工作集收缩不能证明 Private Bytes 降低。尚无 Windows 实测数值。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\platform-probes\device-loss.ps1 -Exe $exe -Renderer software
powershell -NoProfile -ExecutionPolicy Bypass -File tools\platform-probes\vsync-idle.ps1 -Exe $exe -Renderer software -Seconds 10 -Reps 3 -IdleSeconds 0
```

CPU 目标是单核 0.5% 以下、唤起首帧 P95 目标 100 ms 以下；它们是验收目标，不是已达成声明。安装程序与主程序使用同一渲染策略，普通用户无需另选无 GPU 安装包。

发布前覆盖集显、独显、Basic Display Adapter、无 vGPU 虚拟机和 RDP，验证首次安装、窗口无黑屏、缩放/跨屏、不抢焦点、合成文本收录、搜索、粘贴、隐藏 CPU、设备恢复。若 WARP 反复无法展示，再评估 Win32 列表和输入框的独立展示层，共用现有 Core、规则、数据库与热键，不另建存储。

## 断网与便携验证

`offline.ps1` 只用于专用测试桌面。请先用**已有的无网络适配器连接、无可用硬件 GPU 的隔离 Windows 虚拟机**，把包和 `tools/platform-probes` 放到本地，以 Windows PowerShell 5.1 执行：

```powershell
powershell -NoProfile -STA -File tools\platform-probes\offline.ps1 -Exe .\KwikPaste.exe -RequireDisconnected
powershell -NoProfile -STA -File tools\platform-probes\offline.ps1 -PortableZip .\KwikPaste_2.1.5_x64_portable.zip -RequireDisconnected
```

`-RequireDisconnected` 遇到活动的非回环接口会拒绝执行；不会操作网卡、防火墙或代理。不传此项时仅做主进程 TCP/UDP 数字端点采样，不能排除短连接，也不是物理断网证明。便携 ZIP 在随机临时目录解压，要求 `portable.txt`、无预置库，检查 exe 旁实际创建数据库。独立 exe 走自测数据根。测试不读系统剪贴板，不注入到真实应用，涵盖首启默认值、合成中英文代码和 SQL、手动收录、FTS 选中非最新记录、纯文本写回比对、进程重启复查、WARP 非激活出帧、隐藏帧增量和 CPU。`metrics.csv` 仅针对相应进程和环境。真实剪贴板事件、跨应用粘贴、物理断网与驱动故障不能由内存剪贴板自测替代。

Native CI 分平台复用构建产物；Windows 双架构检查 software、模拟无硬件 auto、硬件模式拒绝回退。x64 另测故障注入、隐藏负载、当前用户安装/覆盖/卸载、便携 ZIP 重启。正式发布再验证正式身份及所有用户安装，必须同时通过 macOS 和 Windows 门禁。
