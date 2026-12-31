use crate::target::InstallKind;
use anyhow::{Context, bail};
use std::{io::Read, path::PathBuf};
pub const MAX_PACKAGE_BYTES: u64 = 200 * 1024 * 1024;

/// 下载并验签完成的安装包。
#[derive(Debug, Clone)]
pub struct Package {
    /// 本次更新的临时目录。
    pub dir: PathBuf,
    /// 安装包文件：NSIS 是 `KwikPaste-<v>-installer.exe`，便携版是 zip，macOS 是 `.app.tar.gz`。
    pub file: PathBuf,
    pub(crate) signature: String,
    pub(crate) public_key: String,
    /// 已验签字节的摘要，交接前确认文件没被换掉。
    #[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
    pub(crate) digest: [u8; 32],
}

/// 读出压缩包里的一个文件，最多 [`MAX_PACKAGE_BYTES`]。条目头里声称的大小只用来预分配（同样封顶），
/// 实际读到超过上限就报错：改过的包不能让我们按它声称的大小去分配内存（分配失败直接终止进程）。
#[cfg(any(target_os = "windows", test))]
pub(crate) fn read_entry(entry: impl Read, declared_size: u64) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(declared_size.min(MAX_PACKAGE_BYTES) as usize);
    entry
        .take(MAX_PACKAGE_BYTES + 1)
        .read_to_end(&mut bytes)
        .context("failed to read package entry")?;
    if bytes.len() as u64 > MAX_PACKAGE_BYTES {
        bail!("package entry is larger than {MAX_PACKAGE_BYTES} bytes");
    }
    Ok(bytes)
}
/// 签名记的文件名必须是这个版本、这种安装形态、本机架构的发布产物：同一把密钥签过的 1.x 安装包、
/// 旧版本、别的形态或扩展换进清单都不认。
fn check_signed_name(kind: &InstallKind, version: &str, signed: &str) -> anyhow::Result<()> {
    let matches = kind.asset_suffix(version).is_some_and(|suffix| {
        signed
            .strip_suffix(suffix.as_str())
            .is_some_and(|product| !product.is_empty())
    });
    if !matches {
        bail!("the signature is for {signed}, not the {version} update of this installation");
    }
    Ok(())
}

#[test]
fn signatures_must_name_this_version_kind_and_arch() {
    let (windows, other, mac) = if cfg!(target_arch = "aarch64") {
        ("arm64", "x64", "aarch64")
    } else {
        ("x64", "arm64", "x64")
    };
    let mac_app = InstallKind::MacApp {
        bundle: PathBuf::from("/Applications/KwikPaste.app"),
    };
    for (kind, name) in [
        (
            &InstallKind::Nsis,
            format!("KwikPaste_2.0.10_{windows}-setup.exe"),
        ),
        (
            &InstallKind::Nsis,
            format!("KwikPasteBundleTest_2.0.10_{windows}-setup.exe"),
        ),
        (
            &InstallKind::Portable,
            format!("KwikPaste_2.0.10_{windows}_portable.zip"),
        ),
        (&mac_app, format!("KwikPaste_2.0.10_{mac}.app.tar.gz")),
    ] {
        assert!(check_signed_name(kind, "2.0.10", &name).is_ok(), "{name}");
    }

    // 1.x、旧版本、别的形态、别的架构、扩展，以及 bundle 阶段签的不带版本号的 macOS 包。
    for (kind, name) in [
        (
            &InstallKind::Nsis,
            format!("KwikPaste_1.4.0_{windows}-setup.exe"),
        ),
        (
            &InstallKind::Nsis,
            format!("KwikPaste_2.0.9_{windows}-setup.exe"),
        ),
        (
            &InstallKind::Nsis,
            format!("KwikPaste_12.0.10_{windows}-setup.exe"),
        ),
        (
            &InstallKind::Nsis,
            format!("KwikPaste_2.0.10_{other}-setup.exe"),
        ),
        (&InstallKind::Nsis, format!("_2.0.10_{windows}-setup.exe")),
        (
            &InstallKind::Nsis,
            format!("KwikPaste_2.0.10_{windows}_portable.zip"),
        ),
        (
            &InstallKind::Portable,
            format!("KwikPaste_2.0.10_{windows}-setup.exe"),
        ),
        (
            &InstallKind::Portable,
            "KwikPaste-ext-ocr_2.0.10_windows-x86_64.exe".to_owned(),
        ),
        (&mac_app, "KwikPaste.app.tar.gz".to_owned()),
        (
            &InstallKind::Unmanaged,
            format!("KwikPaste_2.0.10_{windows}-setup.exe"),
        ),
    ] {
        assert!(check_signed_name(kind, "2.0.10", &name).is_err(), "{name}");
    }
}
