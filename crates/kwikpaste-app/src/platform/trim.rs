//! 常驻闲置时收缩工作集；macOS 没有工作集可收，改为让堆把空闲的页还给系统。
//!
//! 面板和其它窗口都关着时进程什么也不画，专用工作集里多半是启动、渲染时碰过之后就不再用的页
//! （GPU 驱动、字体、堆）。面板隐藏、窗口关闭、启动完成后各等 [`IDLE_DELAY`]，期间没有
//! 窗口重新出现就把工作集交还给系统。下次呼出缺的都是软缺页（页还在内存里），实测首帧多约 1.5 ms。

use std::time::Duration;

use gpui::{App, AsyncApp};

use super::panel::{Panel, PanelEvent};

/// 最后一个窗口消失后再等这么久：连续呼出（看一眼、关掉、马上再开）不受影响。
const IDLE_DELAY: Duration = Duration::from_secs(60);
/// 深度闲置只再归还空闲堆页，保留原生句柄、粘贴目标和图形设备。
#[cfg(target_os = "macos")]
const DEEP_IDLE_DELAY: Duration = Duration::from_secs(300);

/// 持有唯一延时任务，重新唤起或改期时直接取消旧计时器。
#[derive(Default)]
struct IdleTrim(Option<gpui::Task<()>>);
impl gpui::Global for IdleTrim {}

/// 启动完成后调用一次：先为启动本身排一次，之后跟着面板隐藏和窗口关闭排期。
pub fn serve(cx: &mut App) {
    let events = cx.global::<Panel>().events().clone();
    cx.subscribe(&events, |_, event: &PanelEvent, cx| match event {
        PanelEvent::Hidden => schedule(cx),
        PanelEvent::Shown => cx.default_global::<IdleTrim>().0 = None,
        _ => {}
    })
    .detach();
    cx.on_window_closed(|cx, _| schedule(cx)).detach();
    schedule(cx);
}

fn schedule(cx: &mut App) {
    let task = cx.spawn(async move |cx: &mut AsyncApp| {
        cx.background_executor().timer(IDLE_DELAY).await;
        if any_visible() {
            return;
        }
        #[cfg(target_os = "windows")]
        if let Err(err) = kwikpaste_os::win::trim_working_set() {
            log::warn!("could not trim the working set: {err}");
        }
        #[cfg(target_os = "macos")]
        {
            release_heap("idle");
            cx.background_executor()
                .timer(DEEP_IDLE_DELAY - IDLE_DELAY)
                .await;
            if any_visible() {
                return;
            }
            release_heap("deep_idle");
        }
    });
    cx.default_global::<IdleTrim>().0 = Some(task);
}

/// 堆回收是独立操作；Info 构建不会求值 debug! 的参数。
#[cfg(target_os = "macos")]
fn release_heap(stage: &str) {
    let released = kwikpaste_os::mac::release_free_heap();
    log::debug!(
        "{stage} returned {} KiB of free heap to the system",
        released / 1024
    );
    if super::probe::enabled() {
        super::probe::view_event(stage, &released.to_string());
    }
}

fn any_visible() -> bool {
    super::panel::is_shown() || any_app_window_visible()
}

/// 枚举本进程的原生顶层窗口，覆盖 GPUI 窗口以及后台线程打开的系统对话框。
#[cfg(target_os = "windows")]
fn any_app_window_visible() -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct Search {
        visible: bool,
    }

    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
        // SAFETY: data 指向本次同步枚举期间存活的 Search。
        let search = unsafe { &mut *(data as *mut Search) };
        let mut process = 0;
        // SAFETY: EnumWindows 提供有效窗口，输出指针指向栈上的 u32。
        unsafe { GetWindowThreadProcessId(window, &mut process) };
        if process == std::process::id() && unsafe { IsWindowVisible(window) } != 0 {
            search.visible = true;
        }
        1
    }

    let mut search = Search { visible: false };
    // SAFETY: 回调不保留指针，search 在同步枚举完成前一直有效。
    if unsafe { EnumWindows(Some(visit), (&mut search as *mut Search) as LPARAM) } == 0 {
        log::warn!(
            "could not enumerate application windows: {}",
            std::io::Error::last_os_error()
        );
        return true;
    }
    search.visible
}

/// 在主线程查询 NSApplication 的全部窗口，包含 NSAlert、面板及编辑器；状态栏图标自己的
/// `NSStatusBarWindow` 一直可见，不算。
#[cfg(target_os = "macos")]
fn any_app_window_visible() -> bool {
    use objc2::runtime::{AnyClass, NSObjectProtocol};

    let Some(main_thread) = objc2::MainThreadMarker::new() else {
        log::warn!("application visibility was queried off the main thread");
        return true;
    };
    let status_bar = AnyClass::get(c"NSStatusBarWindow");
    objc2_app_kit::NSApplication::sharedApplication(main_thread)
        .windows()
        .iter()
        .any(|window| {
            window.isVisible() && status_bar.is_none_or(|class| !window.isKindOfClass(class))
        })
}
