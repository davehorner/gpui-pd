//! Borderless windowed mode, independent of fullscreen and document chrome.
use gpui_kit::Window;
use serde_json::{Value, json};

pub(crate) struct WindowMode {
    pub enabled: bool,
    pub controls: bool,
    pub fullscreen_controls: bool,
    control_press: Option<[f32; 2]>,
    control_dragged: bool,
    pub control_generation: u64,
    pub control_menu: Option<&'static str>,
    hold: Option<(&'static str, web_time::Instant)>,
    hold_position: Option<[f32; 2]>,
    #[cfg(target_os = "windows")]
    control_window_origin: Option<([i32; 2], [i32; 2])>,
    #[cfg(target_os = "windows")]
    control_capture: Option<isize>,
    #[cfg(target_os = "windows")]
    caption: Option<isize>,
    #[cfg(all(target_os = "linux", not(target_family = "wasm")))]
    decorations: Option<gpui_kit::WindowDecorations>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_controls_are_independent_of_borderless_window_controls(){
        let mut mode=WindowMode::default();mode.enabled=true;
        assert!(mode.show_controls(false));assert!(!mode.show_controls(true));
        mode.fullscreen_controls=true;assert!(mode.show_controls(true));
        mode.controls=false;assert!(!mode.show_controls(false));assert!(mode.show_controls(true));
        mode.enabled=false;assert!(mode.show_controls(true));
    }
    #[test]
    fn stationary_hold_opens_and_toggles_menu_without_clicking() {
        let mut mode = WindowMode::default();
        let start = web_time::Instant::now();
        for expected in [Some("fullwindow-close"), None] {
            mode.press_control([20., 10.]);
            mode.hold = Some(("fullwindow-close", start));
            assert!(mode.poll_hold(start + std::time::Duration::from_millis(2999)));
            assert!(!mode.poll_hold(start + std::time::Duration::from_secs(3)));
            assert_eq!(mode.control_menu, expected);
            assert!(!mode.click_control());
        }
    }
    #[test]
    fn holding_still_after_dragging_opens_the_menu() {
        let mut mode=WindowMode::default();let start=web_time::Instant::now();
        mode.press_control([20.,10.]);mode.hold=Some(("fullwindow-minimize",start));
        mode.hold_position=Some([20.,10.]);
        assert!(mode.move_control([100.,10.],true));
        mode.track_hold([100.,10.],start+std::time::Duration::from_secs(2));
        assert!(mode.poll_hold(start+std::time::Duration::from_secs(4)));
        assert!(!mode.poll_hold(start+std::time::Duration::from_secs(5)));
        assert_eq!(mode.control_menu,Some("fullwindow-minimize"));
        assert!(!mode.click_control());
    }
    #[test]
    fn more_movement_restarts_the_hold_and_release_cancels_it() {
        let mut mode=WindowMode::default();let start=web_time::Instant::now();
        mode.press_control([20.,10.]);mode.hold=Some(("fullwindow-close",start));
        mode.hold_position=Some([20.,10.]);
        mode.track_hold([100.,10.],start+std::time::Duration::from_secs(2));
        mode.track_hold([150.,10.],start+std::time::Duration::from_secs(4));
        assert!(mode.poll_hold(start+std::time::Duration::from_secs(6)));
        mode.release_control();
        assert!(!mode.poll_hold(start+std::time::Duration::from_secs(8)));
        assert_eq!(mode.control_menu,None);
    }
    #[test]
    fn click_tolerates_small_pointer_movement() {
        let mut mode = WindowMode::default();
        mode.press_control([20., 10.]);
        assert!(!mode.move_control([22., 11.], true));
        assert!(mode.click_control());
    }
    #[test]
    fn dragging_a_window_button_suppresses_its_click() {
        let mut mode = WindowMode::default();
        mode.press_control([20., 10.]);
        assert!(mode.move_control([26., 10.], true));
        assert!(!mode.move_control([50., 10.], true));
        assert!(!mode.click_control());
        mode.press_control([20., 10.]);
        assert!(mode.click_control());
    }
    #[test]
    fn released_press_does_not_begin_a_window_move() {
        let mut mode = WindowMode::default();
        mode.press_control([20., 10.]);
        assert!(!mode.move_control([40., 10.], false));
        assert!(!mode.move_control([50., 10.], true));
    }
}
impl Default for WindowMode {
    fn default() -> Self {
        Self {
            enabled: false,
            controls: true,
            fullscreen_controls: false,
            control_press: None,
            control_dragged: false,
            control_generation: 0,
            control_menu: None,
            hold: None,
            hold_position: None,
            #[cfg(target_os = "windows")]
            control_window_origin: None,
            #[cfg(target_os = "windows")]
            control_capture: None,
            #[cfg(target_os = "windows")]
            caption: None,
            #[cfg(all(target_os = "linux", not(target_family = "wasm")))]
            decorations: None,
        }
    }
}
impl WindowMode {
    pub fn start_control(&mut self, id: &'static str, point: [f32; 2], window: &Window) {
        self.control_generation = self.control_generation.wrapping_add(1);
        self.press_control(point);
        self.hold = Some((id, web_time::Instant::now()));
        self.hold_position = None;
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows_sys::Win32::{
                Foundation::{POINT, RECT},
                Graphics::Gdi::ClientToScreen,
                UI::{
                    Input::KeyboardAndMouse::SetCapture,
                    WindowsAndMessaging::GetWindowRect,
                },
            };
            self.control_window_origin = None;
            if let Ok(handle) = HasWindowHandle::window_handle(window) {
                if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                    unsafe {
                        let hwnd = handle.hwnd.get() as *mut std::ffi::c_void;
                        SetCapture(hwnd);
                        self.control_capture = Some(handle.hwnd.get());
                        // Input can be queued: the live cursor may already be at the drag's
                        // destination when this press is handled. Anchor to the event itself.
                        let scale=window.scale_factor();
                        let mut cursor=POINT{x:(point[0]*scale).round() as i32,y:(point[1]*scale).round() as i32};
                        let mut rect = RECT {
                            left: 0,
                            top: 0,
                            right: 0,
                            bottom: 0,
                        };
                        if ClientToScreen(hwnd, &mut cursor) != 0
                            && GetWindowRect(handle.hwnd.get() as *mut std::ffi::c_void, &mut rect)
                                != 0
                        {
                            self.control_window_origin =
                                Some(([cursor.x, cursor.y], [rect.left, rect.top]));
                            let scale=window.scale_factor();
                            self.hold_position=Some([cursor.x as f32/scale,cursor.y as f32/scale]);
                        }
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = window;
    }
    pub fn drag_control(&mut self, point: [f32; 2], pressed: bool, window: &Window) {
        #[cfg(not(target_os="windows"))]
        self.track_hold(point,web_time::Instant::now());
        let started = self.move_control(point, pressed);
        #[cfg(target_os = "windows")]
        {
            let _ = started;
            if !pressed {
                self.control_window_origin = None;
                return;
            }
            if !self.control_dragged {
                return;
            }
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows_sys::Win32::{
                Foundation::POINT,
                UI::WindowsAndMessaging::{
                    GetCursorPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
                },
            };
            if let (Some((cursor_origin, window_origin)), Ok(handle)) = (
                self.control_window_origin,
                HasWindowHandle::window_handle(window),
            ) {
                if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                    unsafe {
                        let mut cursor = POINT { x: 0, y: 0 };
                        if GetCursorPos(&mut cursor) != 0 {
                            let scale=window.scale_factor();
                            self.track_hold([cursor.x as f32/scale,cursor.y as f32/scale],web_time::Instant::now());
                            SetWindowPos(
                                handle.hwnd.get() as *mut std::ffi::c_void,
                                std::ptr::null_mut(),
                                window_origin[0] + cursor.x - cursor_origin[0],
                                window_origin[1] + cursor.y - cursor_origin[1],
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                            );
                        }
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        if started {
            Self::move_window(window);
        }
    }
    fn track_hold(&mut self, point:[f32;2], now:web_time::Instant) {
        if let Some((id,_))=self.hold {
            if self.hold_position.is_none_or(|old|(point[0]-old[0]).hypot(point[1]-old[1])>=2.) {
                self.hold_position=Some(point);
                self.hold=Some((id,now));
            }
        }
    }
    pub fn poll_hold(&mut self, now: web_time::Instant) -> bool {
        let Some((id, started)) = self.hold else { return false; };
        if now.duration_since(started).as_secs_f32() >= 3. {
            self.release_control();
            // A completed hold must never also minimize, maximize or close.
            self.control_dragged = true;
            self.control_menu = if self.control_menu == Some(id) { None } else { Some(id) };
            return false;
        }
        true
    }
    pub fn press_control(&mut self, point: [f32; 2]) {
        self.control_press = Some(point);
        self.control_dragged = false;
    }
    pub fn move_control(&mut self, point: [f32; 2], pressed: bool) -> bool {
        let Some(start) = self.control_press else {
            return false;
        };
        if !pressed {
            self.control_press = None;
            return false;
        }
        if (point[0] - start[0]).hypot(point[1] - start[1]) < 4. {
            return false;
        }
        self.control_press = None;
        self.control_dragged = true;
        true
    }
    pub fn click_control(&mut self) -> bool {
        self.control_press = None;
        !std::mem::take(&mut self.control_dragged)
    }
    pub fn release_control(&mut self) {
        self.hold = None;
        self.hold_position = None;
        self.control_press = None;
        #[cfg(target_os = "windows")]
        {
            self.control_window_origin = None;
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture};
            if let Some(hwnd) = self.control_capture.take() {
                unsafe {
                    if GetCapture() == hwnd as *mut std::ffi::c_void {
                        ReleaseCapture();
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    pub fn poll_control_drag(&mut self, window: &Window) -> bool {
        use windows_sys::Win32::{
            Foundation::POINT,
            UI::{
                Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
                WindowsAndMessaging::GetCursorPos,
            },
        };
        let Some((cursor_origin, _)) = self.control_window_origin else {
            return false;
        };
        unsafe {
            if GetAsyncKeyState(VK_LBUTTON as i32) >= 0 {
                self.release_control();
                return false;
            }
            let mut cursor = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut cursor) == 0 {
                return true;
            }
            let press = self.control_press.unwrap_or([0., 0.]);
            let scale = window.scale_factor();
            self.track_hold([cursor.x as f32/scale,cursor.y as f32/scale],web_time::Instant::now());
            self.drag_control(
                [
                    press[0] + (cursor.x - cursor_origin[0]) as f32 / scale,
                    press[1] + (cursor.y - cursor_origin[1]) as f32 / scale,
                ],
                true,
                window,
            );
        }
        true
    }
    pub fn move_window(window: &Window) {
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows_sys::Win32::UI::{
                Input::KeyboardAndMouse::ReleaseCapture,
                WindowsAndMessaging::{GetCursorPos, HTCAPTION, PostMessageW, SC_MOVE, WM_SYSCOMMAND},
            };
            if let Ok(handle) = HasWindowHandle::window_handle(window) {
                if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                    unsafe {
                        ReleaseCapture();
                        let mut cursor = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
                        GetCursorPos(&mut cursor);
                        let position =
                            ((cursor.y as u32 & 0xffff) << 16) | (cursor.x as u32 & 0xffff);
                        PostMessageW(
                            handle.hwnd.get() as *mut std::ffi::c_void,
                            // Enter the native move command directly. Posting
                            // another caption press re-enters GPUI's mouse
                            // handlers, which can consume it before Windows
                            // starts moving the window.
                            WM_SYSCOMMAND,
                            (SC_MOVE | HTCAPTION as u32) as usize,
                            position as isize,
                        );
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        window.start_window_move();
    }
    pub fn toggle_maximize(window: &Window) {
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                IsZoomed, SW_MAXIMIZE, SW_RESTORE, ShowWindowAsync,
            };
            if let Ok(handle) = HasWindowHandle::window_handle(window) {
                if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                    let hwnd = handle.hwnd.get() as *mut std::ffi::c_void;
                    unsafe {
                        ShowWindowAsync(
                            hwnd,
                            if IsZoomed(hwnd) != 0 {
                                SW_RESTORE
                            } else {
                                SW_MAXIMIZE
                            },
                        );
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        window.zoom_window();
    }
    pub fn show_controls(&self, fullscreen:bool)->bool{
        Self::controls_available() && if fullscreen{self.fullscreen_controls}else{self.enabled&&self.controls}
    }
    pub fn controls_available() -> bool {
        cfg!(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "linux",
            target_family = "wasm"
        ))
    }
    pub fn state(&self, window: &Window) -> Value {
        let bounds = window.window_bounds().get_bounds();
        json!({"drag_generation":self.control_generation,"control_menu":self.control_menu,"enabled":self.enabled,"fullwindow_controls":self.controls,"fullscreen_controls":self.fullscreen_controls,"controls_available":Self::controls_available(),"fullscreen":window.is_fullscreen(),"maximized":window.is_maximized(),"bounds":[f32::from(bounds.origin.x),f32::from(bounds.origin.y),f32::from(bounds.size.width),f32::from(bounds.size.height)]})
    }
    pub fn command(&mut self, argument: &str, window: &mut Window) -> Result<String, String> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Options {
            enabled: Option<bool>,
            fullwindow_controls: Option<bool>,
        }
        let options = if argument.is_empty() {
            Options {
                enabled: None,
                fullwindow_controls: None,
            }
        } else {
            let v: Value = serde_json::from_str(argument).map_err(|e| e.to_string())?;
            if let Some(enabled) = v.as_bool() {
                Options {
                    enabled: Some(enabled),
                    fullwindow_controls: None,
                }
            } else {
                serde_json::from_value(v).map_err(|e| e.to_string())?
            }
        };
        self.apply(options.enabled, options.fullwindow_controls, window)?;
        Ok(self.state(window).to_string())
    }
    pub fn apply(
        &mut self,
        enabled: Option<bool>,
        controls: Option<bool>,
        window: &mut Window,
    ) -> Result<(), String> {
        if let Some(enabled) = enabled.filter(|v| *v != self.enabled) {
            if window.is_fullscreen() {
                return Err("Exit fullscreen before changing fullwindow".into());
            }
            #[cfg(target_os = "windows")]
            {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                use windows_sys::Win32::UI::WindowsAndMessaging::*;
                let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)
                    .map_err(|e| e.to_string())?
                    .as_raw()
                else {
                    return Err("Expected a native Windows window".into());
                };
                let hwnd = handle.hwnd.get() as *mut std::ffi::c_void;
                // Preserve resizing, taskbar identity and min/max state. Only the caption changes.
                unsafe {
                    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                    let original = self.caption.unwrap_or(style & WS_CAPTION as isize);
                    let next =
                        (style & !(WS_CAPTION as isize)) | if enabled { 0 } else { original };
                    windows_sys::Win32::Foundation::SetLastError(0);
                    if SetWindowLongPtrW(hwnd, GWL_STYLE, next) == 0
                        && windows_sys::Win32::Foundation::GetLastError() != 0
                    {
                        return Err(std::io::Error::last_os_error().to_string());
                    }
                    if SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    ) == 0
                    {
                        let error = std::io::Error::last_os_error().to_string();
                        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
                        return Err(error);
                    }
                    self.caption.get_or_insert(original);
                }
            }
            #[cfg(target_os = "macos")]
            window.set_native_titlebar_visibility(!enabled);
            #[cfg(all(target_os = "linux", not(target_family = "wasm")))]
            {
                let original = *self
                    .decorations
                    .get_or_insert(match window.window_decorations() {
                        gpui_kit::Decorations::Server => gpui_kit::WindowDecorations::Server,
                        gpui_kit::Decorations::Client { .. } => gpui_kit::WindowDecorations::Client,
                    });
                window.request_decorations(if enabled {
                    gpui_kit::WindowDecorations::Client
                } else {
                    original
                });
            }
            self.enabled = enabled;
        }
        if let Some(controls) = controls {
            self.controls = controls;
        }
        Ok(())
    }
}
