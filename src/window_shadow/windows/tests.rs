//! 仅创建本测试线程拥有的隐藏窗口，不接触桌面上已有的应用窗口。

use std::sync::atomic::{AtomicUsize, Ordering};

use ::windows::{core::PCWSTR, Win32::System::LibraryLoader::GetModuleHandleW};

use super::*;

#[test]
fn resize_targets_cover_all_eight_directions_without_consuming_the_client_area() {
    for (x, y, expected) in [
        (1, 1, Some(HTTOPLEFT)),
        (150, 1, Some(HTTOP)),
        (298, 1, Some(HTTOPRIGHT)),
        (1, 100, Some(HTLEFT)),
        (150, 100, None),
        (298, 100, Some(HTRIGHT)),
        (1, 198, Some(HTBOTTOMLEFT)),
        (150, 198, Some(HTBOTTOM)),
        (298, 198, Some(HTBOTTOMRIGHT)),
        (4, 4, None),
        (295, 195, None),
        (-1, 100, None),
        (150, -1, None),
        (300, 100, None),
        (150, 200, None),
        (i32::MIN, i32::MIN, None),
    ] {
        assert_eq!(resize_hit(x, y, 300, 200, 4), expected, "({x}, {y})");
    }
}

#[test]
fn fractional_dpi_keeps_the_full_resize_strip_and_extended_corner_targets() {
    // 125% DPI 的四逻辑像素边缘占五个物理像素；奇数尺寸也不能少一列。
    for (x, y, expected) in [
        (4, 100, Some(HTLEFT)),
        (5, 100, None),
        (635, 100, None),
        (636, 100, Some(HTRIGHT)),
        (100, 4, Some(HTTOP)),
        (100, 5, None),
        (100, 395, None),
        (100, 396, Some(HTBOTTOM)),
        (14, 2, Some(HTTOPLEFT)),
        (15, 2, Some(HTTOP)),
        (2, 14, Some(HTTOPLEFT)),
        (2, 15, Some(HTLEFT)),
        (626, 2, Some(HTTOPRIGHT)),
        (625, 2, Some(HTTOP)),
        (2, 386, Some(HTBOTTOMLEFT)),
        (2, 385, Some(HTLEFT)),
        (626, 398, Some(HTBOTTOMRIGHT)),
        (625, 398, Some(HTBOTTOM)),
        (5, 5, None),
        (320, 200, None),
    ] {
        assert_eq!(resize_hit(x, y, 641, 401, 5), expected, "({x}, {y})");
    }
    assert_eq!(resize_hit(4, 100, 641, 401, 4), None);
    assert_eq!(resize_hit(2, 14, 641, 401, 4), Some(HTLEFT));
}

static NEXT_WINDOW: AtomicUsize = AtomicUsize::new(0);

struct HiddenWindow {
    hwnd: Option<HWND>,
    class_name: Vec<u16>,
    instance: HINSTANCE,
}

impl HiddenWindow {
    fn new() -> Self {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
            let class_name: Vec<u16> = format!(
                "AsterShadowTest_{}_{}",
                std::process::id(),
                NEXT_WINDOW.fetch_add(1, Ordering::Relaxed)
            )
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
            let class = WNDCLASSW {
                lpfnWndProc: Some(hidden_window_proc),
                hInstance: instance,
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&class), 0, "{:?}", Error::from_win32());
            let mut window = Self {
                hwnd: None,
                class_name,
                instance,
            };
            // 不设置 WS_VISIBLE、不调用 ShowWindow，也不运行消息循环；安装与
            // 销毁触发的同步窗口消息均由创建它的测试线程处理。
            window.hwnd = Some(
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    PCWSTR(window.class_name.as_ptr()),
                    w!("Aster 隐藏窗口投影测试"),
                    WS_OVERLAPPEDWINDOW,
                    -1600,
                    -800,
                    641,
                    401,
                    None,
                    None,
                    Some(instance),
                    None,
                )
                .unwrap(),
            );
            assert!(!IsWindowVisible(window.handle()).as_bool());
            window
        }
    }

    fn handle(&self) -> HWND {
        self.hwnd.unwrap()
    }

    fn close(&mut self) {
        unsafe { DestroyWindow(self.handle()).unwrap() };
        self.hwnd = None;
    }
}

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        unsafe {
            if let Some(hwnd) = self.hwnd.take() {
                let _ = DestroyWindow(hwnd);
            }
            let _ = UnregisterClassW(PCWSTR(self.class_name.as_ptr()), Some(self.instance));
        }
    }
}

unsafe extern "system" fn hidden_window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn native_geometry(window: HWND) -> (RECT, POINT, RECT) {
    let mut client = RECT::default();
    let mut origin = POINT::default();
    let mut outer = RECT::default();
    unsafe {
        GetClientRect(window, &mut client).unwrap();
        assert!(ClientToScreen(window, &mut origin).as_bool());
        GetWindowRect(window, &mut outer).unwrap();
    }
    (client, origin, outer)
}

#[test]
fn installing_twice_preserves_client_geometry_and_owner_destruction_releases_the_shadow() {
    let mut window = HiddenWindow::new();
    let owner = window.handle();
    let before = native_geometry(owner);

    install(owner, 0x1018_2824).unwrap();
    assert_eq!(native_geometry(owner), before, "投影不能挪动或缩小客户区");
    let state = state_for(owner).unwrap();
    let weak = Rc::downgrade(&state);
    let shadow_cell = state.shadow.clone();
    let shadow = shadow_cell.get().unwrap();
    let (client, origin, outer) = before;
    let mut region = RECT::default();
    unsafe {
        assert_eq!(GetWindowRgnBox(owner, &mut region), COMPLEXREGION);
        assert_eq!(
            region,
            RECT {
                left: origin.x - outer.left,
                top: origin.y - outer.top,
                right: origin.x - outer.left + client.right,
                bottom: origin.y - outer.top + client.bottom,
            },
            "系统区域应精确贴合客户区，不能露出经典非客户区粗框"
        );
        assert!(IsWindow(Some(shadow)).as_bool());
        assert!(!IsWindowVisible(shadow).as_bool());
        assert_eq!(GetWindow(shadow, GW_OWNER).unwrap(), owner);
        let styles = GetWindowLongW(shadow, GWL_EXSTYLE) as u32;
        let required = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        assert_eq!(styles & required.0, required.0);
        assert_eq!(styles & WS_EX_APPWINDOW.0, 0);
        assert_eq!(
            SendMessageW(shadow, WM_MOUSEACTIVATE, None, None),
            LRESULT(MA_NOACTIVATE as isize)
        );
    }

    install(owner, 0x1018_2824).unwrap();
    let repeated = state_for(owner).unwrap();
    assert!(Rc::ptr_eq(&state, &repeated));
    assert_eq!(repeated.shadow.get(), Some(shadow));
    assert_eq!(native_geometry(owner), before);
    drop(repeated);
    drop(state);

    window.close();
    assert!(shadow_cell.get().is_none(), "销毁回调必须清空原生句柄");
    assert!(weak.upgrade().is_none(), "subclass 不能泄漏状态强引用");
    unsafe {
        assert!(!IsWindow(Some(shadow)).as_bool());
        assert!(!IsWindow(Some(owner)).as_bool());
    }
}

#[test]
fn native_resize_hit_preserves_signed_screen_coordinates() {
    let window = HiddenWindow::new();
    let owner = window.handle();
    install(owner, 0x1018_2824).unwrap();
    let (client, origin, _) = native_geometry(owner);
    assert!(origin.x < 0 && origin.y < 0);
    let position = |x: i32, y: i32| {
        let x = u32::from(i16::try_from(origin.x + x).unwrap() as u16);
        let y = u32::from(i16::try_from(origin.y + y).unwrap() as u16);
        LPARAM((x | y << 16) as isize)
    };
    let state = state_for(owner).unwrap();
    assert_eq!(
        state.resize_hit(position(1, client.bottom / 2)),
        Some(HTLEFT)
    );
    assert_eq!(state.resize_hit(position(client.right / 2, 1)), Some(HTTOP));
    assert_eq!(
        state.resize_hit(position(client.right / 2, client.bottom / 2)),
        None
    );
    assert_eq!(state.resize_hit(position(-1, client.bottom / 2)), None);
}

#[test]
fn theme_updates_reuse_the_hidden_companion_without_allocating_bitmaps() {
    let window = HiddenWindow::new();
    let owner = window.handle();
    install(owner, 0x1018_2824).unwrap();
    let state = state_for(owner).unwrap();
    let shadow = state.shadow.get().unwrap();
    let geometry = native_geometry(owner);

    for border in [0x1018_2824, 0xffff_ff29, 0xffff_ff29, 0x1018_2824] {
        set_border(owner, border);
        let current = state_for(owner).unwrap();
        assert!(Rc::ptr_eq(&state, &current));
        assert_eq!(current.border.get(), border);
        assert_eq!(current.shadow.get(), Some(shadow));
        assert!(current.bitmap.borrow().is_none());
        assert_eq!(native_geometry(owner), geometry);
        unsafe {
            assert!(!IsWindowVisible(owner).as_bool());
            assert!(!IsWindowVisible(shadow).as_bool());
        }
    }
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn snap_expansion_fills_adjacent_tiles_and_preserves_asymmetric_dpi_insets() {
    for (target, client, expected) in [
        (
            rect(0, 0, 960, 1080),
            rect(8, 0, 952, 1072),
            rect(-8, 0, 968, 1088),
        ),
        (
            rect(960, 0, 1920, 1080),
            rect(968, 0, 1912, 1072),
            rect(952, 0, 1928, 1088),
        ),
        // 分数 DPI 下两侧可能因取整相差一像素；负坐标与顶部偏移也须保留。
        (
            rect(-1601, -701, -401, 799),
            rect(-1591, -698, -412, 786),
            rect(-1611, -704, -390, 812),
        ),
        (
            rect(-1920, -1080, -960, 0),
            rect(-1910, -1080, -970, -10),
            rect(-1930, -1080, -950, 10),
        ),
        (
            rect(10, 20, 811, 621),
            rect(10, 20, 811, 621),
            rect(10, 20, 811, 621),
        ),
    ] {
        assert_eq!(
            expand_snap_rect(target, client),
            Some(expected),
            "target={target:?}, client={client:?}"
        );
    }
}

#[test]
fn invalid_client_probes_never_shrink_or_invert_the_snap_target() {
    let target = rect(0, 0, 960, 1080);
    for client in [
        rect(-1, 0, 952, 1072),
        rect(8, -1, 952, 1072),
        rect(8, 0, 961, 1072),
        rect(8, 0, 952, 1081),
        rect(8, 0, 8, 1072),
        rect(9, 0, 8, 1072),
        rect(8, 1, 952, 1),
        rect(8, 2, 952, 1),
    ] {
        assert_eq!(expand_snap_rect(target, client), None, "{client:?}");
    }
    for invalid_target in [
        rect(0, 0, 0, 1080),
        rect(1, 0, 0, 1080),
        rect(0, 0, 960, 0),
        rect(0, 1, 960, 0),
    ] {
        assert_eq!(
            expand_snap_rect(invalid_target, invalid_target),
            None,
            "{invalid_target:?}"
        );
    }
}

#[test]
fn snap_expansion_rejects_overflow_in_each_edge_and_in_the_final_window_size() {
    for (target, client) in [
        (
            rect(i32::MIN + 2, 0, i32::MIN + 100, 100),
            rect(i32::MIN + 5, 0, i32::MIN + 100, 100),
        ),
        (
            rect(0, i32::MIN + 2, 100, i32::MIN + 100),
            rect(0, i32::MIN + 5, 100, i32::MIN + 100),
        ),
        (
            rect(i32::MAX - 100, 0, i32::MAX - 2, 100),
            rect(i32::MAX - 100, 0, i32::MAX - 5, 100),
        ),
        (
            rect(0, i32::MAX - 100, 100, i32::MAX - 2),
            rect(0, i32::MAX - 100, 100, i32::MAX - 5),
        ),
        // 坐标本身合法，扩展后的宽高仍可能超过 WINDOWPOS 的 i32 范围。
        (
            rect(-1_073_741_820, 0, 1_073_741_820, 100),
            rect(-1_073_741_810, 0, 1_073_741_810, 100),
        ),
        (
            rect(0, -1_073_741_820, 100, 1_073_741_820),
            rect(0, -1_073_741_810, 100, 1_073_741_810),
        ),
        (rect(i32::MIN, 0, i32::MAX, 100), rect(1, 0, i32::MAX, 100)),
        (rect(0, i32::MIN, 100, i32::MAX), rect(0, 1, 100, i32::MAX)),
    ] {
        assert_eq!(
            expand_snap_rect(target, client),
            None,
            "target={target:?}, client={client:?}"
        );
    }
}

#[test]
fn representable_snap_targets_at_the_integer_limits_remain_usable() {
    assert_eq!(
        expand_snap_rect(
            rect(i32::MIN + 8, 0, i32::MIN + 968, 100),
            rect(i32::MIN + 16, 0, i32::MIN + 960, 92),
        ),
        Some(rect(i32::MIN, 0, i32::MIN + 976, 108))
    );
    assert_eq!(
        expand_snap_rect(
            rect(i32::MAX - 968, 0, i32::MAX - 8, 100),
            rect(i32::MAX - 960, 0, i32::MAX - 16, 92),
        ),
        Some(rect(i32::MAX - 976, 0, i32::MAX, 108))
    );
}

#[test]
fn an_unsnapped_window_discards_old_compensation_and_keeps_proposed_positions() {
    let window = HiddenWindow::new();
    let owner = window.handle();
    install(owner, 0x1018_2824).unwrap();
    assert!(!unsafe { IsWindowArranged(owner) }.as_bool());
    let state = state_for(owner).unwrap();
    let geometry = native_geometry(owner);
    let shadow = state.shadow.get().unwrap();

    // 仅凭目标矩形贴着屏幕边缘，不能把普通移动或还原认作 Shell 分屏。
    for (x, y, cx, cy) in [
        (0, 0, 960, 1080),
        (-1920, -1080, 960, 1080),
        (120, 80, 1440, 900),
    ] {
        let mut position = WINDOWPOS {
            hwnd: owner,
            x,
            y,
            cx,
            cy,
            flags: SWP_NOZORDER | SWP_NOACTIVATE,
            ..Default::default()
        };
        let proposed = position;
        state.compensated_snap.set(Some(rect(-8, 0, 968, 1088)));
        state.compensate_snap(&mut position);
        assert_eq!(position, proposed);
        assert!(state.compensated_snap.get().is_none());
        assert_eq!(native_geometry(owner), geometry);
        assert_eq!(state.shadow.get(), Some(shadow));
    }
    unsafe {
        assert!(!IsWindowVisible(owner).as_bool());
        assert!(!IsWindowVisible(shadow).as_bool());
    }
}

#[test]
fn manual_resize_messages_do_not_leave_the_next_move_loop_marked_as_resizing() {
    let window = HiddenWindow::new();
    let owner = window.handle();
    install(owner, 0x1018_2824).unwrap();
    let state = state_for(owner).unwrap();
    let geometry = native_geometry(owner);
    let mut proposed = geometry.2;

    unsafe {
        SendMessageW(owner, WM_ENTERSIZEMOVE, None, None);
        assert!(!state.resizing.get());
        SendMessageW(
            owner,
            WM_SIZING,
            Some(WPARAM(WMSZ_RIGHT as usize)),
            Some(LPARAM((&mut proposed as *mut RECT) as isize)),
        );
        assert!(state.resizing.get());
        SendMessageW(owner, WM_EXITSIZEMOVE, None, None);
        assert!(!state.resizing.get());
        SendMessageW(owner, WM_ENTERSIZEMOVE, None, None);
        assert!(!state.resizing.get());
        SendMessageW(owner, WM_EXITSIZEMOVE, None, None);
        assert!(!state.resizing.get());
        assert!(!IsWindowVisible(owner).as_bool());
    }
    assert_eq!(native_geometry(owner), geometry);
}
