# Windows D3D11 / WARP 验收

完全退出已有实例后再执行，第二实例只转交命令，不能替换正在使用的设备。

```powershell
.\KwikPaste.exe --renderer=auto
.\KwikPaste.exe --renderer=hardware
.\KwikPaste.exe --renderer=software
```

命令行覆盖通用设置的渲染选项，启动 GPUI 前生效。`auto` 优先枚举非软件适配器，包括集显；硬件设备创建或能力检查不通过则尝试 WARP。`hardware` 禁止回退，`software` 跳过硬件枚举。安装界面 `--setup` 也使用自动策略，无需拆分安装包。WARP 仍需系统 Direct3D 运行时与可用的桌面会话。

`gpui-pre-windows` 补丁 0017/0018：显式适配器配 `UNKNOWN`，WARP 使用空适配器和 `D3D_DRIVER_TYPE_WARP`，通过设备查询实际适配器。检查 FL 11.1/11.0/10.1 和结构缓冲区能力，软件设备使用较小初始图集、非 DirectComposition 的 HWND 交换链和低开销效果。日志区分 `renderer=hardware` 和 `renderer=software D3D11 WARP`。设备初始化回退不等于覆盖所有后续交换链或驱动故障。

## 验证范围

本机只完成 Windows 渲染 crate 的 x64 MSVC 独立类型检查（关闭默认 manifest 功能）；缺少 Windows SDK 和资源编译工具，未完成整包构建或运行。原生 CI 新增强制软件和模拟无硬件两条启动测试，要求应用报告实际软件设备且有面板渲染帧。该 CI 尚未运行，不等价于断言最终画面或实机操作成功。

在专用 Windows 测试桌面、无其它实例时执行：

```powershell
$exe = 'target\x86_64-pc-windows-msvc\release\KwikPaste.exe'
1..3 | ForEach-Object {
  powershell -NoProfile -STA -File tools\platform-probes\memory.ps1 -Exe $exe -Renderer software -Records 1000 -HiddenSeconds 120
}
```

探针使用专属自测目录并会清空该目录，测量期间会驱动测试桌面。分别用 `auto`、`hardware` 重跑，核对实际设备日志。CSV 记录总工作集、私有工作集、Private Bytes（MiB）和进程累计 CPU 秒数。相邻样本 CPU 秒差除以墙钟秒差乘 100 得单核百分比。工作集收缩不能证明 Private Bytes 降低。尚无 Windows 实测数值。

发布前覆盖集显、独显、Basic Display Adapter、无 vGPU 虚拟机和 RDP，验证首次安装、窗口无黑屏、缩放/跨屏、不抢焦点、合成文本收录、搜索、粘贴、隐藏 CPU、设备恢复。若 WARP 反复无法展示，再评估 Win32 列表和输入框的独立展示层，共用现有 Core、规则、数据库与热键，不另建存储。
