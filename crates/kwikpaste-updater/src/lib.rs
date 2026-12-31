//! 仅测试旧安装包交接、签名与清单格式，不参与应用构建，不包含网络传输。
#![cfg(test)]

use std::ffi::OsString;
use std::path::Path;

mod handoff;
mod manifest;
mod os;
mod package;
mod target;
mod testing;
mod verify;

pub const SILENT_DONE_HOLD: std::time::Duration = std::time::Duration::from_millis(800);

/// 静默重启保留参数并补上托盘启动标记；手动更新保持其余参数不变。
///
/// 去掉崩溃重启的参数：新版本带着它会当成崩溃后拉起的进程，进入降级模式。冷启动时带的备份文件也去掉，
/// 否则新版本会再导入一次。Windows 还去掉提权重启标记：安装器拉起的新进程不带管理员令牌，带着标记它就
/// 不再按设置提权。
fn restart_args(args: Vec<OsString>, silent: bool) -> Vec<OsString> {
    use kwikpaste_os::single_instance::{CRASH_DEGRADED_ARG, RELAUNCHED_AFTER_CRASH_ARG};

    let mut kept = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == RELAUNCHED_AFTER_CRASH_ARG {
            args.next();
            continue;
        }
        #[cfg(target_os = "windows")]
        if arg == kwikpaste_os::win::admin::ADMIN_RESTARTED_ARG {
            continue;
        }
        if arg != CRASH_DEGRADED_ARG && !kwikpaste_core::backup::is_backup_path(Path::new(&arg)) {
            kept.push(arg);
        }
    }
    if silent
        && !kept
            .iter()
            .any(|arg| arg == kwikpaste_os::autostart::AUTO_LAUNCH_ARG)
    {
        kept.push(kwikpaste_os::autostart::AUTO_LAUNCH_ARG.into());
    }
    kept
}

#[test]
fn silent_nsis_parameters_and_hidden_restart_arguments_preserve_manual_mode() {
    use crate::handoff::nsis;
    use kwikpaste_os::autostart::AUTO_LAUNCH_ARG;

    let original = vec![OsString::from("a b"), OsString::from("/custom")];
    let args = restart_args(original.clone(), true);
    assert_eq!(
        nsis::parameters(&args, true),
        "/S /R /UPDATE /ARGS \"a b\" \"/custom\" --auto-launch"
    );
    assert_eq!(restart_args(args.clone(), true), args);
    assert_eq!(
        restart_args(Vec::new(), true),
        vec![OsString::from(AUTO_LAUNCH_ARG)]
    );
    assert_eq!(restart_args(original.clone(), false), original);
    let crashed = [
        "/custom",
        "--relaunched-after-crash",
        "3",
        "--crash-degraded",
        "D:/Backups/history.KwikPasteBak",
    ];
    assert_eq!(
        restart_args(crashed.map(OsString::from).to_vec(), false),
        vec![OsString::from("/custom")]
    );
    #[cfg(target_os = "windows")]
    assert_eq!(
        restart_args(
            vec![OsString::from(
                kwikpaste_os::win::admin::ADMIN_RESTARTED_ARG
            )],
            false
        ),
        Vec::<OsString>::new()
    );
    assert_eq!(nsis::parameters(&[], false), "/P /R /UPDATE /ARGS");
}
