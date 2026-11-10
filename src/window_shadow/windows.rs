//! 原生外框适配只操作本应用的 HWND；不修改桌面合成或全系统投影设置。

use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    rc::Rc,
};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    core::{w, Error, Result},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::{
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

use super::raster::{self, ShadowRaster};

#[cfg(test)]
mod tests;

const SUBCLASS_ID: usize = 0x41535452;

pub(super) fn hwnd(window: &gpui::Window) -> Option<HWND> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    Some(HWND(handle.hwnd.get() as *mut _))
}

/// 安装失败时恢复原生装饰；只有 subclass 成功后才转交状态所有权。
pub(super) fn install(owner: HWND, border: u32) -> Result<()> {
    if state_for(owner).is_some() {
        return Ok(());
    }
    let state = Rc::new(ShadowState {
        owner,
        shadow: Rc::new(Cell::new(None)),
        border: Cell::new(border),
        region: Cell::new(None),
        bitmap: RefCell::new(None),
        resizing: Cell::new(false),
        compensated_snap: Cell::new(None),
        syncing: Cell::new(false),
        closed: Cell::new(false),
        reported_error: Cell::new(false),
    });
    unsafe {
        let instance = HINSTANCE(GetWindowLongPtrW(owner, GWLP_HINSTANCE) as *mut _);
        let class = WNDCLASSW {
            lpfnWndProc: Some(shadow_proc),
            hInstance: instance,
            lpszClassName: w!("AsterWindowShadow"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Error::from_win32());
        }
        // owned 窗口始终在主人之上，故位图正文必须透明。LAYERED + TRANSPARENT
        // 使整张影窗穿透鼠标；NOACTIVATE / TOOLWINDOW 避免焦点与任务栏入口。
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.lpszClassName,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            Some(owner),
            None,
            Some(instance),
            Some(Rc::as_ptr(&state.shadow).cast()),
        )?;

        let data = Rc::into_raw(state.clone()) as usize;
        if !SetWindowSubclass(owner, Some(owner_proc), SUBCLASS_ID, data).as_bool() {
            drop(Rc::from_raw(data as *const ShadowState));
            return Err(Error::from_win32());
        }
        let result = set_nc_policy(owner, DWMNCRP_DISABLED).and_then(|_| state.sync());
        if let Err(error) = result {
            // 安装期的同步消息也可能销毁 owner。WM_NCDESTROY 已消费 raw Rc 时，
            // 不能再次释放，也不能向可能已复用的 HWND 恢复装饰。
            if !state.closed.replace(true) {
                if RemoveWindowSubclass(owner, Some(owner_proc), SUBCLASS_ID).as_bool() {
                    drop(Rc::from_raw(data as *const ShadowState));
                }
                SetWindowRgn(owner, None, true);
                let _ = set_nc_policy(owner, DWMNCRP_USEWINDOWSTYLE);
            }
            return Err(error);
        }
    }
    Ok(())
}

pub(super) fn set_border(owner: HWND, border: u32) {
    if let Some(state) = state_for(owner) {
        if state.border.replace(border) != border {
            state.sync_or_hide();
        }
    }
}

fn set_nc_policy(owner: HWND, policy: DWMNCRENDERINGPOLICY) -> Result<()> {
    unsafe {
        DwmSetWindowAttribute(
            owner,
            DWMWA_NCRENDERING_POLICY,
            (&policy as *const DWMNCRENDERINGPOLICY).cast(),
            size_of::<DWMNCRENDERINGPOLICY>() as u32,
        )
    }
}

fn state_for(owner: HWND) -> Option<Rc<ShadowState>> {
    let mut data = 0;
    unsafe {
        if !GetWindowSubclass(owner, Some(owner_proc), SUBCLASS_ID, Some(&mut data)).as_bool() {
            return None;
        }
        Some(clone_state(data))
    }
}

unsafe fn clone_state(data: usize) -> Rc<ShadowState> {
    let pointer = data as *const ShadowState;
    // 所有回调都在创建 HWND 的线程上。临时强引用跨过原生调用，防止嵌套销毁
    // 释放 subclass 的那份所有权后，外层位置/尺寸回调仍访问已释放状态。
    unsafe {
        Rc::increment_strong_count(pointer);
        Rc::from_raw(pointer)
    }
}

unsafe extern "system" fn owner_proc(
    owner: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        if message == WM_NCDESTROY {
            let state = Rc::from_raw(data as *const ShadowState);
            state.closed.set(true);
            let _ = RemoveWindowSubclass(owner, Some(owner_proc), SUBCLASS_ID);
            state.destroy_shadow();
            return DefSubclassProc(owner, message, wparam, lparam);
        }
        let state = clone_state(data);
        if !state.closed.get() {
            match message {
                WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => state.resizing.set(false),
                WM_SIZING => state.resizing.set(true),
                WM_WINDOWPOSCHANGING => {
                    state.compensate_snap(&mut *(lparam.0 as *mut WINDOWPOS));
                }
                _ => {}
            }
        }
        if message == WM_NCHITTEST && !state.closed.get() {
            if let Some(hit) = state.resize_hit(lparam) {
                return LRESULT(hit as isize);
            }
        }
        // 先让 GPUI 完成尺寸、DPI 与窗口状态更新，再读最终客户区。
        let result = DefSubclassProc(owner, message, wparam, lparam);
        if matches!(
            message,
            WM_WINDOWPOSCHANGED
                | WM_SIZE
                | WM_SHOWWINDOW
                | WM_DPICHANGED
                | WM_STYLECHANGED
                | WM_EXITSIZEMOVE
        ) {
            state.sync_or_hide();
        }
        result
    }
}

unsafe extern "system" fn shadow_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            let pointer = create.lpCreateParams as *const Cell<Option<HWND>>;
            SetWindowLongPtrW(window, GWLP_USERDATA, pointer as isize);
            (*pointer).set(Some(window));
        } else if message == WM_NCDESTROY {
            let pointer = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Cell<Option<HWND>>;
            if !pointer.is_null() {
                (*pointer).set(None);
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            }
        } else if message == WM_MOUSEACTIVATE {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

struct ShadowState {
    owner: HWND,
    // 独立分配的 Cell 也供影窗的销毁回调访问；系统提前销毁 owned 窗口时立即
    // 清空句柄，避免退出时误用被系统复用的 HWND。
    shadow: Rc<Cell<Option<HWND>>>,
    border: Cell<u32>,
    region: Cell<Option<RegionKey>>,
    bitmap: RefCell<Option<(BitmapKey, Rc<Bitmap>)>>,
    resizing: Cell<bool>,
    compensated_snap: Cell<Option<RECT>>,
    syncing: Cell<bool>,
    closed: Cell<bool>,
    reported_error: Cell<bool>,
}

impl ShadowState {
    fn compensate_snap(&self, position: &mut WINDOWPOS) {
        unsafe {
            if !IsWindowArranged(self.owner).as_bool()
                || IsZoomed(self.owner).as_bool()
                || IsIconic(self.owner).as_bool()
                || GetWindowLongW(self.owner, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0
            {
                self.compensated_snap.set(None);
                return;
            }
            if self.syncing.get()
                || self.resizing.get()
                || position.flags.0 & (SWP_NOMOVE | SWP_NOSIZE).0 != 0
            {
                return;
            }
            let Some(right) = position.x.checked_add(position.cx) else {
                return;
            };
            let Some(bottom) = position.y.checked_add(position.cy) else {
                return;
            };
            let target = RECT {
                left: position.x,
                top: position.y,
                right,
                bottom,
            };
            if self.compensated_snap.get() == Some(target) {
                return;
            }
            // DWM 关闭后，Shell 把分屏区域直接用作外窗矩形。询问 GPUI 本次
            // 尺寸/DPI 下的客户区，再在同一位置事务里补偿，保留系统分屏状态。
            let mut probe_position = *position;
            let mut probe = NCCALCSIZE_PARAMS {
                rgrc: [target; 3],
                lppos: &mut probe_position,
            };
            SendMessageW(
                self.owner,
                WM_NCCALCSIZE,
                Some(WPARAM(1)),
                Some(LPARAM((&mut probe as *mut NCCALCSIZE_PARAMS) as isize)),
            );
            let Some(expanded) = expand_snap_rect(target, probe.rgrc[0]) else {
                return;
            };
            if self.closed.get() {
                return;
            }
            position.x = expanded.left;
            position.y = expanded.top;
            position.cx = expanded.right - expanded.left;
            position.cy = expanded.bottom - expanded.top;
            self.compensated_snap.set(Some(expanded));
        }
    }

    fn sync(&self) -> Result<()> {
        if self.closed.get() || self.syncing.replace(true) {
            return Ok(());
        }
        struct SyncGuard<'a>(&'a Cell<bool>);
        impl Drop for SyncGuard<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        let _guard = SyncGuard(&self.syncing);
        let Some(shadow) = self.shadow.get() else {
            return Ok(());
        };
        unsafe {
            if IsIconic(self.owner).as_bool() {
                let _ = ShowWindow(shadow, SW_HIDE);
                return Ok(());
            }
            let frame = Frame::read(self.owner)?;
            let region = frame.region();
            if self.region.get() != Some(region) {
                // SetWindowRgn 会同步发送位置消息，先更新缓存并持有重入保护。
                self.region.set(Some(region));
                if let Err(error) = region.apply(self.owner) {
                    self.region.set(None);
                    return Err(error);
                }
            }
            if !frame.floating || !IsWindowVisible(self.owner).as_bool() {
                let _ = ShowWindow(shadow, SW_HIDE);
                return Ok(());
            }

            let key = BitmapKey {
                width: frame.width,
                height: frame.height,
                dpi: frame.dpi,
                border: self.border.get(),
            };
            let cached = self.bitmap.borrow().clone();
            let (bitmap, redraw) =
                if let Some((_, bitmap)) = cached.filter(|(cached_key, _)| *cached_key == key) {
                    (bitmap, false)
                } else {
                    let raster = raster::rasterize(
                        key.width,
                        key.height,
                        key.dpi as f32 / 96.,
                        key.border.to_be_bytes(),
                    )
                    .ok_or_else(|| Error::from_hresult(E_INVALIDARG))?;
                    let bitmap = Rc::new(Bitmap::new(raster)?);
                    (bitmap, true)
                };
            let position = POINT {
                x: frame.x - bitmap.padding,
                y: frame.y - bitmap.padding,
            };
            if redraw {
                let source = POINT::default();
                let size = SIZE {
                    cx: bitmap.width,
                    cy: bitmap.height,
                };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    shadow,
                    None,
                    Some(&position),
                    Some(&size),
                    Some(bitmap.dc),
                    Some(&source),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                )?;
                // 上传失败时不提交缓存，否则下一帧会误以为旧影窗已经拥有新位图。
                self.bitmap.replace(Some((key, bitmap.clone())));
            }
            // 普通移动只移 HWND，不重新生成整张位图，不改变 owner 的前后层级。
            SetWindowPos(
                shadow,
                None,
                position.x,
                position.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
            )?;
        }
        Ok(())
    }

    fn sync_or_hide(&self) {
        if let Err(error) = self.sync() {
            if let Some(shadow) = self.shadow.get() {
                unsafe {
                    let _ = ShowWindow(shadow, SW_HIDE);
                }
            }
            if !self.reported_error.replace(true) {
                eprintln!("更新窗口投影失败: {error}");
            }
        }
    }

    fn resize_hit(&self, position: LPARAM) -> Option<u32> {
        unsafe {
            if IsZoomed(self.owner).as_bool()
                || IsIconic(self.owner).as_bool()
                || GetWindowLongW(self.owner, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0
            {
                return None;
            }
            let mut point = POINT {
                x: (position.0 as u16 as i16) as i32,
                y: ((position.0 >> 16) as u16 as i16) as i32,
            };
            if !ScreenToClient(self.owner, &mut point).as_bool() {
                return None;
            }
            let mut client = RECT::default();
            GetClientRect(self.owner, &mut client).ok()?;
            let dpi = GetDpiForWindow(self.owner).max(96);
            let edge = (4. * dpi as f32 / 96.).ceil() as i32;
            resize_hit(point.x, point.y, client.right, client.bottom, edge)
        }
    }

    fn destroy_shadow(&self) {
        if let Some(shadow) = self.shadow.take() {
            unsafe {
                let _ = DestroyWindow(shadow);
            }
        }
    }
}

fn expand_snap_rect(target: RECT, client: RECT) -> Option<RECT> {
    if target.left >= target.right
        || target.top >= target.bottom
        || client.left < target.left
        || client.top < target.top
        || client.right > target.right
        || client.bottom > target.bottom
        || client.left >= client.right
        || client.top >= client.bottom
    {
        return None;
    }
    let expanded = RECT {
        left: target
            .left
            .checked_sub(client.left.checked_sub(target.left)?)?,
        top: target
            .top
            .checked_sub(client.top.checked_sub(target.top)?)?,
        right: target
            .right
            .checked_add(target.right.checked_sub(client.right)?)?,
        bottom: target
            .bottom
            .checked_add(target.bottom.checked_sub(client.bottom)?)?,
    };
    expanded.right.checked_sub(expanded.left)?;
    expanded.bottom.checked_sub(expanded.top)?;
    Some(expanded)
}

impl Drop for ShadowState {
    fn drop(&mut self) {
        self.destroy_shadow();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BitmapKey {
    width: i32,
    height: i32,
    dpi: u32,
    border: u32,
}

struct Frame {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    offset_x: i32,
    offset_y: i32,
    dpi: u32,
    floating: bool,
}

impl Frame {
    fn read(owner: HWND) -> Result<Self> {
        unsafe {
            let mut client = RECT::default();
            let mut outer = RECT::default();
            let mut origin = POINT::default();
            GetClientRect(owner, &mut client)?;
            GetWindowRect(owner, &mut outer)?;
            ClientToScreen(owner, &mut origin).ok()?;
            Ok(Self {
                x: origin.x,
                y: origin.y,
                width: client.right,
                height: client.bottom,
                offset_x: origin.x - outer.left,
                offset_y: origin.y - outer.top,
                dpi: GetDpiForWindow(owner).max(96),
                floating: !IsZoomed(owner).as_bool()
                    && !IsWindowArranged(owner).as_bool()
                    && GetWindowLongW(owner, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0,
            })
        }
    }

    fn region(&self) -> RegionKey {
        RegionKey {
            x: self.offset_x,
            y: self.offset_y,
            width: self.width,
            height: self.height,
            radius: if self.floating {
                (raster::CORNER_RADIUS * self.dpi as f32 / 96.).round() as i32
            } else {
                0
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RegionKey {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    radius: i32,
}

impl RegionKey {
    fn apply(self, owner: HWND) -> Result<()> {
        unsafe {
            // 禁用 DWM 非客户区后经典粗框会露出，按客户区裁掉它；不改变原生
            // 外窗矩形或 GPUI 缓存的 frame offset，因此布局和 Snap 的位置仍一致。
            let region = if self.radius == 0 {
                CreateRectRgn(self.x, self.y, self.x + self.width, self.y + self.height)
            } else {
                CreateRoundRectRgn(
                    self.x,
                    self.y,
                    self.x + self.width + 1,
                    self.y + self.height + 1,
                    self.radius * 2,
                    self.radius * 2,
                )
            };
            if region.is_invalid() {
                return Err(Error::from_win32());
            }
            if SetWindowRgn(owner, Some(region), true) == 0 {
                let error = Error::from_win32();
                let _ = DeleteObject(region.into());
                return Err(error);
            }
            // SetWindowRgn 成功后系统持有并释放 HRGN。
            Ok(())
        }
    }
}

fn resize_hit(x: i32, y: i32, width: i32, height: i32, edge: i32) -> Option<u32> {
    if x < 0 || y < 0 || x >= width || y >= height {
        return None;
    }
    let left = x < edge;
    let right = x >= width - edge;
    let top = y < edge;
    let bottom = y >= height - edge;
    // 角区沿相邻边延长，避免圆角裁切后只剩极小的对角缩放命中点。
    let corner = edge * 3;
    if (left && y < corner) || (top && x < corner) {
        Some(HTTOPLEFT)
    } else if (right && y < corner) || (top && x >= width - corner) {
        Some(HTTOPRIGHT)
    } else if (left && y >= height - corner) || (bottom && x < corner) {
        Some(HTBOTTOMLEFT)
    } else if (right && y >= height - corner) || (bottom && x >= width - corner) {
        Some(HTBOTTOMRIGHT)
    } else if left {
        Some(HTLEFT)
    } else if right {
        Some(HTRIGHT)
    } else if top {
        Some(HTTOP)
    } else if bottom {
        Some(HTBOTTOM)
    } else {
        None
    }
}

struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    width: i32,
    height: i32,
    padding: i32,
}

impl Bitmap {
    fn new(raster: ShadowRaster) -> Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err(Error::from_win32());
            }
            let mut bitmap = Self {
                dc,
                bitmap: HBITMAP::default(),
                previous: HGDIOBJ::default(),
                width: raster.width,
                height: raster.height,
                padding: raster.padding,
            };
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: raster.width,
                    biHeight: -raster.height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            bitmap.bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            bitmap.previous = SelectObject(dc, bitmap.bitmap.into());
            if bitmap.previous.is_invalid() || bitmap.previous.0 as isize == -1 {
                bitmap.previous = HGDIOBJ::default();
                return Err(Error::from_win32());
            }
            std::ptr::copy_nonoverlapping(
                raster.bgra.as_ptr(),
                bits.cast::<u8>(),
                raster.bgra.len(),
            );
            Ok(bitmap)
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_invalid() {
                SelectObject(self.dc, self.previous);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(self.bitmap.into());
            }
            let _ = DeleteDC(self.dc);
        }
    }
}
