# Lite 本地构建与手动发布

推送 `main` 或标签不会构建安装包。构建和校验不需要 GitHub Actions，也不会上传文件。只有显式执行 `--draft` 才会提交到 `zhihengdu/KwikPaste` 的 GitHub Releases；最后一步由维护者在网页上确认发布。不要把 `dist/` 提交进 Git。

## 1. 准备同一份源码

- 以根 `Cargo.toml` 的 `[workspace.package]` 版本为准，同步根 `Cargo.lock`、`docs/CHANGELOG.md` 和 `docs/CHANGELOG.zh-CN.md`。按 [2.1.5 版本说明](RELEASE_2.1.5.zh-CN.md) 编写 `docs/RELEASE_<版本>.zh-CN.md`，包含八个包和 `SHA256SUMS.txt` 的版本化链接。不要改旧 Tauri 版的版本号。
- 将源码和说明提交并推送到 Fork 的 `main`。在 macOS 和 Windows 上分别检出同一提交，核对 `git rev-parse HEAD`，记录完整 SHA。使用 Git 原生检出，不要从另一系统直接复制源码：已发布的 SQL 迁移在 Windows 必须是 CRLF，macOS 必须是 LF。若 Windows 检出不符，用 `git clone -c core.autocrlf=true` 重新检出到新目录，不要改 SQL 或 `.gitattributes`。
- 两端都需要 Git、Rustup（仓库固定工具链）、Node.js 24、pnpm 10，先运行 `pnpm install --frozen-lockfile`。macOS 安装 Xcode 及 Metal 工具链，Windows 安装 Visual Studio C++ 工具（x64 和 ARM64 MSVC）、Windows SDK、Git for Windows 和 PowerShell。

## 2. 在各自系统上打包

在仓库根目录操作。脚本一次构建**当前平台的两个架构**，不是在任一系统上构建全部四个架构。

```sh
# macOS
rustup target add aarch64-apple-darwin x86_64-apple-darwin
node scripts/release/build-lite.mjs
```

```powershell
# Windows
rustup target add x86_64-pc-windows-msvc aarch64-pc-windows-msvc
node scripts/release/build-lite.mjs
```

每台机器各生成 4 个文件到 `dist/lite-v<版本>/`，也可通过 `--out <空目录>` 另存。脚本拒绝覆盖非空目录，使用 `production-identity`、Windows 静态 CRT 和 macOS ad-hoc 签名；不生成更新清单、上游签名或镜像。macOS 应用未公证，Windows 包未签 Authenticode。

构建前运行 `cargo fmt --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 和 `cargo test --locked --workspace`。打包后在隔离环境核对安装、升级、卸载、便携重启、两种 Mac 归档和 [Windows WARP / 离线探针](WINDOWS_NO_GPU.md)。正式身份可能覆盖现有安装，不要拿个人数据目录做实验。构建成功不代表上述测试通过。

## 3. 合并、校验、上传草稿

把两端同一 SHA 的 8 个文件放进同一目录：Windows 两个 `-setup.exe` 和两个 `_portable.zip`、Mac 两个 `.dmg` 和两个 `.app.tar.gz`。不要放日志、旧校验文件或其他平台的签名清单。以下命令默认使用 `dist/lite-v<版本>/`，可加 `--dir <目录>`。

```sh
# 只做本地校验；首次生成 SHA256SUMS.txt，以后验证，不覆盖
node scripts/release/publish-lite.mjs

# 用已登录且能写入该 Fork 的 gh；用两台构建机记录的同一完整 SHA 替换占位符
node scripts/release/publish-lite.mjs --draft --sha "<40位构建提交SHA>"
```

脚本读取版本说明、检查包结构及 SHA-256。新建草稿时远端 `main` 必须仍指向构建提交。重试只补缺少的附件、同步标题和说明；已有附件摘要不一致、同名标签指向其他提交或版本已公开都会停止，不覆盖、不移动标签。仅修订说明时继续使用实际构建 SHA，不要换成文档提交的 SHA。

在 [Releases](https://github.com/zhihengdu/KwikPaste/releases) 打开对应草稿，核对构建提交和说明，下载附件到另一目录并与原文件比对。macOS 可在下载目录运行 `shasum -a 256 -c SHA256SUMS.txt`，Windows 用 `Get-FileHash -Algorithm SHA256 <文件>` 逐个核对。确认验收完成后再点 **Publish release**，随后核对标签、下载链接和 Latest。脚本不会替你公开发布。
