// Win32 绑定层：所有 FFI 声明、结构体、常量集中在这里。
// 业务代码不直接碰 extern，全部经 main.rs 调用。
#![allow(non_snake_case, dead_code, non_camel_case_types)]

use std::ffi::c_void;

pub type HWND = isize;
pub type HINSTANCE = isize;
pub type HBRUSH = isize;
pub type HDC = isize;
pub type HMENU = isize;
pub type HFONT = isize;
pub type LPARAM = isize;
pub type WPARAM = usize;
pub type LRESULT = isize;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub w_param: WPARAM,
    pub l_param: LPARAM,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct CHARRANGE {
    pub cp_min: i32,
    pub cp_max: i32,
}

/// CHARFORMAT2W：RichEdit 2.0+ 的字符格式，支持 CFM_BACKCOLOR（行背景色）。
#[repr(C)]
pub struct CHARFORMAT2W {
    pub cb_size: u32,
    pub dw_mask: u32,
    pub dw_effects: u32,
    pub y_height: i32,
    pub y_offset: i32,
    pub cr_text_color: u32,
    pub b_char_set: u8,
    pub b_pitch_and_family: u8,
    pub sz_face_name: [u16; 32],
    pub w_weight: u16,
    pub s_spacing: i16,
    pub cr_back_color: u32,
    pub lcid: u32,
    pub dw_reserved: u32,
    pub s_style: i16,
    pub w_kerning: u16,
    pub b_underline_type: u8,
    pub b_animation: u8,
    pub b_rev_author: u8,
    pub b_reserved1: u8,
}

pub type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: Option<WNDPROC>,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: HINSTANCE,
    pub h_icon: isize,
    pub h_cursor: isize,
    pub hbr_background: HBRUSH,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: isize,
}

#[repr(C)]
pub struct OPENFILENAMEW {
    pub l_struct_size: u32,
    pub hwnd_owner: HWND,
    pub h_instance: HINSTANCE,
    pub lpstr_filter: *const u16,
    pub lpstr_custom_filter: *mut u16,
    pub n_max_cust_filter: u32,
    pub n_filter_index: u32,
    pub lpstr_file: *mut u16,
    pub n_max_file: u32,
    pub lpstr_file_title: *mut u16,
    pub n_max_file_title: u32,
    pub lpstr_initial_dir: *const u16,
    pub lpstr_title: *const u16,
    pub flags: u32,
    pub n_file_offset: u16,
    pub n_file_extension: u16,
    pub lpstr_def_ext: *const u16,
    pub l_cust_data: LPARAM,
    pub lpfn_hook: *mut c_void,
    pub lp_template_name: *const u16,
    pub pv_reserved: *mut c_void,
    pub dw_reserved: u32,
    pub flags_ex: u32,
}

#[link(name = "user32")]
extern "system" {
    pub fn GetSysColorBrush(index: i32) -> isize;
    pub fn DrawEdge(dc: HDC, r: *mut RECT, edge: u32, flags: u32) -> i32;
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        dwex: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        hinst: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    pub fn DefWindowProcW(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    pub fn GetMessageW(msg: *mut MSG, h: HWND, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(msg: *const MSG) -> i32;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn PostMessageW(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> i32;
    pub fn SendMessageW(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    pub fn ShowWindow(h: HWND, cmd: i32) -> i32;
    pub fn SetWindowPos(h: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    pub fn GetClientRect(h: HWND, r: *mut RECT) -> i32;
    pub fn MessageBoxW(h: HWND, text: *const u16, caption: *const u16, ty: u32) -> i32;
    pub fn DestroyWindow(h: HWND) -> i32;
    pub fn SetFocus(h: HWND) -> HWND;
    pub fn CreateMenu() -> HMENU;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(menu: HMENU, flags: u32, id: usize, item: *const u16) -> i32;
    pub fn GetWindowTextLengthW(h: HWND) -> i32;
    pub fn GetWindowTextW(h: HWND, buf: *mut u16, max: i32) -> i32;
    pub fn SetWindowTextW(h: HWND, text: *const u16) -> i32;
    pub fn EnableWindow(h: HWND, enable: i32) -> i32;
    pub fn GetCursorPos(p: *mut POINT) -> i32;
    pub fn ScreenToClient(h: HWND, p: *mut POINT) -> i32;
    pub fn GetWindowLongPtrW(h: HWND, index: i32) -> isize;
    pub fn SetWindowLongPtrW(h: HWND, index: i32, value: isize) -> isize;
    pub fn CallWindowProcW(p: isize, h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    pub fn InvalidateRect(h: HWND, r: *const RECT, erase: i32) -> i32;
    pub fn GetDlgItem(h: HWND, id: i32) -> HWND;
    pub fn IsWindowVisible(h: HWND) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(ofn: *mut OPENFILENAMEW) -> i32;
    pub fn GetSaveFileNameW(ofn: *mut OPENFILENAMEW) -> i32;
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_xppm: i32,
    pub bi_yppm: i32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub header: BITMAPINFOHEADER,
    pub colors: [u32; 3],
}

#[repr(C)]
pub struct DRAWITEMSTRUCT {
    pub ctl_type: u32,
    pub ctl_id: u32,
    pub item_id: u32,
    pub item_action: u32,
    pub item_state: u32,
    pub hwnd_item: HWND,
    pub hdc: HDC,
    pub rc_item: RECT,
    pub item_data: usize,
}

#[link(name = "gdi32")]
extern "system" {
    pub fn GetDC(h: HWND) -> HDC;
    pub fn ReleaseDC(h: HWND, dc: HDC) -> i32;
    pub fn CreateDIBSection(
        dc: HDC,
        bi: *const BITMAPINFO,
        usage: u32,
        bits: *mut *mut c_void,
        section: isize,
        offset: u32,
    ) -> isize;
    pub fn DeleteObject(o: isize) -> i32;
    pub fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub fn DeleteDC(dc: HDC) -> i32;
    pub fn SelectObject(dc: HDC, obj: isize) -> isize;
    pub fn BitBlt(dst: HDC, x: i32, y: i32, w: i32, h: i32, src: HDC, sx: i32, sy: i32, rop: u32) -> i32;
    pub fn FillRect(dc: HDC, r: *const RECT, brush: isize) -> i32;
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> HFONT;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    pub fn LoadLibraryW(name: *const u16) -> HINSTANCE;
}

// ---------------- 常量 ----------------
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_HSCROLL: u32 = 0x0010_0000;
pub const WS_BORDER: u32 = 0x0080_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
pub const ES_MULTILINE: u32 = 0x0004;
pub const ES_AUTOVSCROLL: u32 = 0x0040;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const ES_WANTRETURN: u32 = 0x1000;
pub const ES_READONLY: u32 = 0x0800;
pub const SS_SUNKEN: u32 = 0x0000_1000;
pub const SS_LEFT: u32 = 0;

pub const CS_HREDRAW: u32 = 0x0002;
pub const CS_VREDRAW: u32 = 0x0001;
pub const CW_USEDEFAULT: i32 = 0x8000_0000u32 as i32;
pub const SW_SHOW: i32 = 5;
pub const COLOR_WINDOW: u32 = 5;

pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_SETREDRAW: u32 = 0x000B;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_LBUTTONUP: u32 = 0x0202;

pub const EM_SETSEL: u32 = 0x00B1;
pub const EM_SCROLLCARET: u32 = 0x00B7;
pub const EM_REPLACESEL: u32 = 0x00C2;
pub const EM_EXSETSEL: u32 = 0x0437;
pub const EM_CHARFROMPOS: u32 = 0x00D7;
pub const EM_EXLINEFROMCHAR: u32 = 0x043B;
pub const EM_LINEINDEX: u32 = 0x00BB;
pub const EM_LINELENGTH: u32 = 0x00C1;
pub const EM_SETCHARFORMAT: u32 = 0x0444;
pub const EM_SETBKGNDCOLOR: u32 = 0x0443;

pub const SCF_SELECTION: usize = 0x0001;

pub const CFM_BACKCOLOR: u32 = 0x0400_0000;
pub const CFM_COLOR: u32 = 0x4000_0000;
pub const CFM_FACE: u32 = 0x2000_0000;
pub const CFM_SIZE: u32 = 0x8000_0000;

pub const WM_USER: u32 = 0x0400;
pub const PBM_SETMARQUEE: u32 = WM_USER + 10;
pub const PBM_SETPOS: u32 = WM_USER + 2;
pub const PBM_SETRANGE: u32 = WM_USER + 1;

pub const WM_APP_LOG: u32 = WM_USER + 101;
pub const WM_APP_DONE: u32 = WM_USER + 102;

pub const MB_ICONERROR: u32 = 0x0000_0010;

pub const MF_STRING: u32 = 0x0000_0000;
pub const MF_POPUP: u32 = 0x0000_0010;
pub const MF_SEPARATOR: u32 = 0x0000_0800;

pub const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
pub const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
pub const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
pub const OFN_HIDEREADONLY: u32 = 0x0000_0004;

pub const GWLP_WNDPROC: i32 = -4;

// 工具条图标（自绘按钮 + DIB 蒙版绘制）
pub const BS_OWNERDRAW: u32 = 0x0000_000B;
pub const WM_DRAWITEM: u32 = 0x002B;
pub const ODS_SELECTED: u32 = 0x0001;
pub const ILC_MASK: u32 = 0x0001;
pub const ILC_COLOR32: u32 = 0x0020;
pub const ILD_TRANSPARENT: u32 = 0x0001;
pub const DIB_RGB_COLORS: u32 = 0;
pub const BI_RGB: u32 = 0;
pub const COLOR_BTNFACE: i32 = 15;
pub const EDGE_SUNKEN: u32 = 0x0000_000A;
pub const BF_RECT: u32 = 0x0000_000F;
pub const IDC_ARROW444: isize = 32512;
pub const SRCAND: u32 = 0x0088_00C6;
pub const SRCPAINT: u32 = 0x00EE_0086;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BLENDFUNCTION {
    pub blend_op: u8,
    pub blend_flags: u8,
    pub src_constant_alpha: u8,
    pub alpha_format: u8,
}

#[link(name = "msimg32")]
extern "system" {
    pub fn AlphaBlend(
        dc_dst: HDC,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        dc_src: HDC,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        bf: BLENDFUNCTION,
    ) -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    pub fn ImageList_Create(cx: i32, cy: i32, flags: u32, initial: i32, grow: i32) -> isize;
    pub fn ImageList_Add(himl: isize, bitmap: isize, mask: isize) -> isize;
    pub fn ImageList_Draw(himl: isize, index: i32, dc: HDC, x: i32, y: i32, style: u32) -> i32;
}

// 颜色（COLORREF = 0x00BBGGRR）
pub const RGB_WHITE: u32 = 0x00FF_FFFF;
pub const RGB_RED_BG: u32 = 0x00C8_C8FF; // 淡红底 RGB(255,200,200)
pub const RGB_YELLOW_BG: u32 = 0x00C8_FFFF; // 淡黄底 RGB(255,255,200)
pub const RGB_RED: u32 = 0x0000_00FF;
pub const RGB_ORANGE: u32 = 0x0000_80FF;
pub const RGB_BLUE: u32 = 0x00FF_0000;

pub fn w(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

pub fn wp(v: &Vec<u16>) -> *const u16 {
    v.as_ptr()
}
