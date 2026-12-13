// Orwell Dev-C++ —— Rust 重写 · 第 4 批
// 新增：左侧行号栏（与编辑区滚动同步）+ C 语法高亮（只改字色，保留错误行红底）
// 第 3 批：编译一律走 Makefile —— 目录没 Makefile 就自动生成，单文件也跑 mingw32-make。
// 控件全部换成 RICHEDIT20W（Win7 自带 riched20.dll），用 CHARFORMAT2W 的 CFM_BACKCOLOR 做行背景。

mod win;
use win::*;

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;

// ---------------- 诊断 ----------------
#[derive(Clone, Debug)]
pub struct Diag {
    file: String,
    line: u32,
    col: u32,
    level: u8, // 2=error 1=warning
}

fn parse_diag(s: &str) -> Option<Diag> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() < 4 {
        return None;
    }
    let mut i = 1usize;
    while i < parts.len() {
        if parts[i].trim().parse::<u32>().is_ok() {
            break;
        }
        i += 1;
    }
    if i >= parts.len() {
        return None;
    }
    let file = parts[..i].join(":");
    let line: u32 = parts[i].trim().parse().ok()?;
    let col: u32 = parts
        .get(i + 1)
        .and_then(|x| x.trim().parse().ok())
        .unwrap_or(0);
    let rest = parts[i + 2..].join(":");
    let level = if rest.contains("error") {
        2
    } else if rest.contains("warning") {
        1
    } else {
        0
    };
    if level == 0 {
        return None;
    }
    Some(Diag {
        file,
        line,
        col,
        level,
    })
}

fn basename(p: &str) -> String {
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()
}

// ---------------- 全局 ----------------
struct Ctx {
    hwnd: HWND,
    edit: HWND,
    log: HWND,
    gutter: HWND,
    status: HWND,
    prog: HWND,
}

static mut CTX: Option<Ctx> = None;
static mut CUR_PATH: Option<String> = None;
static mut CURRENT_EXE: Option<String> = None;
static mut RUN_AFTER_BUILD: bool = false;
static mut LOG_MAP: Vec<Option<Diag>> = Vec::new();
static mut LOG_SUBCLASSED: bool = false;

static QUEUE: Mutex<Vec<(String, Option<Diag>)>> = Mutex::new(Vec::new());

// ---------------- 文本 ----------------
fn get_edit_text(h: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(h);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        GetWindowTextW(h, buf.as_mut_ptr(), len + 1);
        buf.truncate(len as usize);
        String::from_utf16_lossy(&buf)
    }
}

fn set_edit_text(h: HWND, s: &str) {
    unsafe {
        SetWindowTextW(h, wp(&w(s)));
    }
}

unsafe fn set_fmt(h: HWND, cp_min: i32, cp_max: i32, mask: u32, color: u32, back: u32) {
    let mut cr = CHARRANGE { cp_min, cp_max };
    SendMessageW(h, EM_EXSETSEL, 0, &mut cr as *mut _ as LPARAM);
    let mut cf = std::mem::zeroed::<CHARFORMAT2W>();
    cf.cb_size = std::mem::size_of::<CHARFORMAT2W>() as u32;
    cf.dw_mask = mask;
    cf.cr_text_color = color;
    cf.cr_back_color = back;
    SendMessageW(h, EM_SETCHARFORMAT, SCF_SELECTION, &mut cf as *mut _ as LPARAM);
}

unsafe fn append_log(h: HWND, line: &str, color: u32, back: u32) {
    SendMessageW(h, EM_SETSEL, -1isize as WPARAM, -1 as LPARAM);
    let mask = CFM_COLOR | CFM_BACKCOLOR;
    set_fmt(h, -1, -1, mask, color, back);
    let ws = w(&format!("{line}\r\n"));
    SendMessageW(h, EM_REPLACESEL, 0, ws.as_ptr() as LPARAM);
    SendMessageW(h, EM_SCROLLCARET, 0, 0);
}

unsafe fn clear_highlights(h: HWND) {
    set_fmt(h, 0, -1, CFM_COLOR | CFM_BACKCOLOR, 0x0000_0000, RGB_WHITE);
}

unsafe fn mark_line(h: HWND, line0: i32, back: u32) {
    if line0 < 0 {
        return;
    }
    let cp = SendMessageW(h, EM_LINEINDEX, line0 as WPARAM, 0) as i32;
    if cp < 0 {
        return;
    }
    let len = SendMessageW(h, EM_LINELENGTH, cp as WPARAM, 0) as i32;
    let end = if len < 1 { cp + 1 } else { cp + len };
    set_fmt(h, cp, end, CFM_BACKCOLOR, 0, back);
}

unsafe fn jump_to_line(h: HWND, line0: i32) {
    let cp = SendMessageW(h, EM_LINEINDEX, line0 as WPARAM, 0) as i32;
    if cp < 0 {
        return;
    }
    SendMessageW(h, EM_EXSETSEL, 0, &mut CHARRANGE { cp_min: cp, cp_max: cp } as *mut _ as LPARAM);
    SendMessageW(h, EM_SCROLLCARET, 0, 0);
    SetFocus(h);
}

fn log_now(text: &str) {
    unsafe {
        if let Some(c) = &CTX {
            SendMessageW(c.log, WM_SETREDRAW, 0, 0);
            for line in text.lines() {
                append_log(c.log, line, 0x0000_0000, RGB_WHITE);
                LOG_MAP.push(None);
            }
            SendMessageW(c.log, WM_SETREDRAW, 1, 0);
            InvalidateRect(c.log, std::ptr::null(), 0);
        }
    }
}

fn set_status(text: &str) {
    unsafe {
        if let Some(c) = &CTX {
            SetWindowTextW(c.status, wp(&w(text)));
        }
    }
}

// ---------------- 编译 ----------------
fn exe_path_for(src: Option<&String>) -> String {
    match src {
        Some(p) => {
            let mut p2 = p.clone();
            if let Some(pos) = p2.rfind('.') {
                p2.truncate(pos);
            }
            format!("{p2}.exe")
        }
        None => "a.exe".to_string(),
    }
}

fn push_log(s: String, d: Option<Diag>) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push((s, d));
    }
}

/// 找编译器：环境变量 ORWELL_GCC > 自身目录下的 toolchain\bin\gcc.exe（安装器带的）> PATH 里的 gcc
fn gcc_path() -> String {
    if let Ok(p) = std::env::var("ORWELL_GCC") {
        if !p.is_empty() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("toolchain").join("bin").join("gcc.exe");
            if bundled.exists() {
                return bundled.to_string_lossy().to_string();
            }
        }
    }
    "gcc".to_string()
}

/// 找 make：同目录 toolchain\bin\mingw32-make.exe > PATH
fn make_path() -> String {
    if let Ok(p) = std::env::var("ORWELL_MAKE") {
        if !p.is_empty() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for n in ["mingw32-make.exe", "make.exe"] {
                let cand = dir.join("toolchain").join("bin").join(n);
                if cand.exists() {
                    return cand.to_string_lossy().to_string();
                }
            }
        }
    }
    "mingw32-make".to_string()
}

/// 没有 Makefile 就自动生成一个：单文件也走 make
fn ensure_makefile(dir: &std::path::Path, src_name: &str, target: &str) -> Result<bool, String> {
    let mk = dir.join("Makefile");
    if mk.exists() {
        return Ok(false);
    }
    let text = format!(
        "# 由 Orwell Dev-C++ 自动生成\nCC ?= gcc\nCFLAGS := -std=gnu99 -O2\nTARGET := {target}\nSRCS := {src_name}\n\nall: $(TARGET)\n\n$(TARGET): $(SRCS)\n\t$(CC) $(CFLAGS) -o $@ $^\n\nclean:\n\trm -f $(TARGET) *.o\n"
    );
    std::fs::write(&mk, text).map_err(|e| format!("写 Makefile 失败: {e}"))?;
    Ok(true)
}

/// 在 dir 里跑 mingw32-make，输出逐行进日志，诊断照样高亮
fn run_make(dir: PathBuf) {
    let m = make_path();
    log_now(&format!("[Make] {}  (工作目录 {})", m, dir.display()));
    set_status("make 构建中...");
    let hwnd = unsafe { CTX.as_ref().unwrap().hwnd };
    std::thread::spawn(move || {
        let mut cmd = Command::new(&m);
        cmd.current_dir(&dir);
        // 把自带工具链塞进 PATH，Makefile 里 CC ?= gcc 才找得到
        if let Ok(exe) = std::env::current_exe() {
            if let Some(d) = exe.parent() {
                let bin = d.join("toolchain").join("bin");
                if bin.exists() {
                    let old = std::env::var("PATH").unwrap_or_default();
                    cmd.env("PATH", format!("{};{}", bin.to_string_lossy(), old));
                }
            }
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        match cmd.spawn() {
            Ok(mut child) => {
                let mut readers = Vec::new();
                if let Some(so) = child.stdout.take() {
                    let h = hwnd;
                    readers.push(std::thread::spawn(move || {
                        for line in BufReader::new(so).lines().flatten() {
                            let d = parse_diag(&line);
                            push_log(line, d);
                            unsafe { PostMessageW(h, WM_APP_LOG, 0, 0) };
                        }
                    }));
                }
                if let Some(se) = child.stderr.take() {
                    let h = hwnd;
                    readers.push(std::thread::spawn(move || {
                        for line in BufReader::new(se).lines().flatten() {
                            let d = parse_diag(&line);
                            push_log(line, d);
                            unsafe { PostMessageW(h, WM_APP_LOG, 0, 0) };
                        }
                    }));
                }
                let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
                for r in readers {
                    let _ = r.join();
                }
                push_log(
                    if code == 0 {
                        "[Done] make 成功".to_string()
                    } else {
                        format!("[Error] make 失败，退出码 {code}")
                    },
                    None,
                );
                unsafe {
                    PostMessageW(hwnd, WM_APP_LOG, 0, 0);
                    PostMessageW(hwnd, WM_APP_DONE, code as usize, 0);
                }
            }
            Err(e) => {
                push_log(format!("[Fatal] 启动 make 失败: {e}"), None);
                unsafe {
                    PostMessageW(hwnd, WM_APP_LOG, 0, 0);
                    PostMessageW(hwnd, WM_APP_DONE, 1, 0);
                }
            }
        }
    });
}

fn reset_log_ui() {
    unsafe {
        if let Some(c) = &CTX {
            EnableWindow(c.hwnd, 0);
            SendMessageW(c.prog, PBM_SETMARQUEE, 1, 0);
            SendMessageW(c.log, WM_SETREDRAW, 0, 0);
            SetWindowTextW(c.log, wp(&w("")));
            SendMessageW(c.log, WM_SETREDRAW, 1, 0);
            clear_highlights(c.edit);
        }
        LOG_MAP.clear();
    }
}

/// 编译一律走 Makefile：目录里没有就自动生成一个，再调 mingw32-make
fn compile_async(src: Option<String>, run_after: bool) {
    unsafe {
        RUN_AFTER_BUILD = run_after;
    }
    reset_log_ui();

    let p = match src {
        Some(p) => p,
        None => {
            log_now("[Compile] 先保存源文件再编");
            unsafe {
                if let Some(c) = &CTX {
                    EnableWindow(c.hwnd, 1);
                    SendMessageW(c.prog, PBM_SETMARQUEE, 0, 0);
                }
            }
            return;
        }
    };
    let dir = match std::path::Path::new(&p).parent() {
        Some(d) => d.to_path_buf(),
        None => PathBuf::from("."),
    };
    let src_name = basename(&p);
    let out_full = exe_path_for(Some(&p));
    let target = basename(&out_full);

    match ensure_makefile(&dir, &src_name, &target) {
        Ok(true) => log_now("[Make] 目录里没有 Makefile，已自动生成（单文件也走 make）"),
        Ok(false) => log_now("[Make] 复用目录里已有的 Makefile"),
        Err(e) => {
            log_now(&format!("[Fatal] {e}"));
            return;
        }
    }
    unsafe { CURRENT_EXE = Some(out_full) };
    run_make(dir);
}

// ---------------- 文件 ----------------
fn open_file() {
    unsafe {
        let hwnd = CTX.as_ref().unwrap().hwnd;
        let mut buf = vec![0u16; 1024];
        let filter: Vec<u16> = "C/C++ 源文件\0*.c;*.cpp;*.h;*.hpp\0所有文件\0*.*\0"
            .encode_utf16()
            .collect();
        let title = w("打开源文件");
        let defext = w("c");
        let mut ofn = OPENFILENAMEW {
            l_struct_size: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwnd_owner: hwnd,
            h_instance: GetModuleHandleW(std::ptr::null()),
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: buf.as_mut_ptr(),
            n_max_file: buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: std::ptr::null(),
            lpstr_title: title.as_ptr(),
            flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: defext.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: std::ptr::null_mut(),
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        if GetOpenFileNameW(&mut ofn) == 0 {
            return;
        }
        let path = String::from_utf16_lossy(
            &buf.iter().take_while(|&&c| c != 0).cloned().collect::<Vec<u16>>(),
        );
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                set_edit_text(CTX.as_ref().unwrap().edit, &text);
                CUR_PATH = Some(path.clone());
                set_status(&path);
                log_now(&format!("[Open] {path}"));
                highlight_syntax();
                GUTTER_LINES = -1;
                refresh_gutter();
            }
            Err(e) => {
                MessageBoxW(
                    hwnd,
                    wp(&w(&format!("无法读取文件:\r\n{e}"))),
                    wp(&w("错误")),
                    MB_ICONERROR,
                );
            }
        }
    }
}

fn save_file(force_dialog: bool) {
    unsafe {
        let hwnd = CTX.as_ref().unwrap().hwnd;
        let mut path = CUR_PATH.clone();
        if path.is_none() || force_dialog {
            let mut buf = vec![0u16; 1024];
            let filter: Vec<u16> = "C/C++ 源文件\0*.c;*.cpp\0所有文件\0*.*\0"
                .encode_utf16()
                .collect();
            let title = w("保存源文件");
            let defext = w("c");
            let mut ofn = OPENFILENAMEW {
                l_struct_size: std::mem::size_of::<OPENFILENAMEW>() as u32,
                hwnd_owner: hwnd,
                h_instance: GetModuleHandleW(std::ptr::null()),
                lpstr_filter: filter.as_ptr(),
                lpstr_custom_filter: std::ptr::null_mut(),
                n_max_cust_filter: 0,
                n_filter_index: 1,
                lpstr_file: buf.as_mut_ptr(),
                n_max_file: buf.len() as u32,
                lpstr_file_title: std::ptr::null_mut(),
                n_max_file_title: 0,
                lpstr_initial_dir: std::ptr::null(),
                lpstr_title: title.as_ptr(),
                flags: OFN_OVERWRITEPROMPT | OFN_HIDEREADONLY,
                n_file_offset: 0,
                n_file_extension: 0,
                lpstr_def_ext: defext.as_ptr(),
                l_cust_data: 0,
                lpfn_hook: std::ptr::null_mut(),
                lp_template_name: std::ptr::null(),
                pv_reserved: std::ptr::null_mut(),
                dw_reserved: 0,
                flags_ex: 0,
            };
            if GetSaveFileNameW(&mut ofn) == 0 {
                return;
            }
            path = Some(String::from_utf16_lossy(
                &buf.iter().take_while(|&&c| c != 0).cloned().collect::<Vec<u16>>(),
            ));
        }
        let p = path.unwrap();
        let text = get_edit_text(CTX.as_ref().unwrap().edit);
        if let Err(e) = std::fs::write(&p, text) {
            MessageBoxW(
                hwnd,
                wp(&w(&format!("保存失败:\r\n{e}"))),
                wp(&w("错误")),
                MB_ICONERROR,
            );
        } else {
            CUR_PATH = Some(p.clone());
            set_status(&p);
            log_now(&format!("[Save] {p}"));
        }
    }
}

// ---------------- 菜单 ----------------
fn build_menu() -> HMENU {
    unsafe {
        let mb = CreateMenu();
        let file = CreatePopupMenu();
        AppendMenuW(file, MF_STRING, 1, wp(&w("新建\tCtrl+N")));
        AppendMenuW(file, MF_STRING, 2, wp(&w("打开...\tCtrl+O")));
        AppendMenuW(file, MF_STRING, 3, wp(&w("保存\tCtrl+S")));
        AppendMenuW(file, MF_STRING, 4, wp(&w("另存为...")));
        AppendMenuW(file, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(file, MF_STRING, 99, wp(&w("退出")));
        AppendMenuW(mb, MF_POPUP, file as usize, wp(&w("文件")));
        let comp = CreatePopupMenu();
        AppendMenuW(comp, MF_STRING, 10, wp(&w("编译\tF9")));
        AppendMenuW(comp, MF_STRING, 11, wp(&w("运行\tF10")));
        AppendMenuW(comp, MF_STRING, 12, wp(&w("编译并运行\tF11")));
        AppendMenuW(comp, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(comp, MF_STRING, 13, wp(&w("跳到第一个错误")));
        AppendMenuW(comp, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(comp, MF_STRING, 14, wp(&w("用 Makefile 构建\tF12")));
        AppendMenuW(comp, MF_STRING, 20, wp(&w("清空日志")));
        AppendMenuW(mb, MF_POPUP, comp as usize, wp(&w("执行")));
        let help = CreatePopupMenu();
        AppendMenuW(help, MF_STRING, 30, wp(&w("关于")));
        AppendMenuW(mb, MF_POPUP, help as usize, wp(&w("帮助")));
        mb
    }
}

// ---------------- 布局 ----------------
fn layout(hwnd: HWND) {
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        let cw = r.right - r.left;
        let ch = r.bottom - r.top;
        let status_h = 24;
        let log_h = (ch as f32 * 0.32) as i32;
        let edit_h = ch - status_h - log_h - 8;
        SetWindowPos(c.gutter, 0, 4, 4, 42, edit_h, 0);
        SetWindowPos(c.edit, 0, 50, 4, cw - 54, edit_h, 0);
        SetWindowPos(c.prog, 0, 4, 4 + edit_h + 2, cw - 8, 6, 0);
        SetWindowPos(c.log, 0, 4, 4 + edit_h + 10, cw - 8, log_h - 14, 0);
        SetWindowPos(c.status, 0, 0, ch - status_h, cw, status_h, 0);
    }
}

// ---------------- 行号 + 语法高亮 ----------------
const MSG_SETEVENTMASK: u32 = 0x445;
const MSG_GETFIRSTVISIBLELINE: u32 = 0xCE;
const MSG_LINESCROLL: u32 = 0xB6;
const MSG_GETLINECOUNT: u32 = 0xBA;
const MSG_EXGETSEL: u32 = 0x434;
const EN_CHANGE: u16 = 0x0300;
const EN_VSCROLL: u16 = 0x0602;
const EVENTMASK_CHANGE_SCROLL: usize = 0x1 | 0x4;
const WM_APP_HL: u32 = WM_USER + 103;

const C_TEXT: u32 = 0x0000_0000;
const C_KW: u32 = 0x00A0_0000;   // 蓝
const C_STR: u32 = 0x0015_15A3;  // 暗红
const C_COM: u32 = 0x0000_8000;  // 绿
const C_NUM: u32 = 0x0080_0080;  // 紫

static KW: [&str; 40] = [
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double",
    "else", "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long",
    "register", "restrict", "return", "short", "signed", "sizeof", "static", "struct",
    "switch", "typedef", "union", "unsigned", "void", "volatile", "while", "_Bool",
    "NULL", "true", "false", "printf", "scanf",
];

static mut GUTTER_TOP: i32 = -1;
static mut GUTTER_LINES: i32 = -1;
static mut HL_PENDING: bool = false;

fn ch_count(s: &str) -> i32 {
    s.chars().count() as i32
}

/// 刷新左侧行号（行数没变就不重建）
fn refresh_gutter() {
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let lines = SendMessageW(c.edit, MSG_GETLINECOUNT, 0, 0) as i32;
        if lines == GUTTER_LINES {
            return;
        }
        GUTTER_LINES = lines;
        let mut buf = String::with_capacity((lines.max(1) as usize) * 8);
        for n in 1..=lines.max(1) {
            buf.push_str(&format!("{n}\r\n"));
        }
        SetWindowTextW(c.gutter, wp(&w(&buf)));
        GUTTER_TOP = -1;
        sync_gutter();
    }
}

/// 编辑区滚了就按行差滚行号栏
fn sync_gutter() {
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let first = SendMessageW(c.edit, MSG_GETFIRSTVISIBLELINE, 0, 0) as i32;
        if GUTTER_TOP < 0 {
            GUTTER_TOP = first;
            return;
        }
        let delta = first - GUTTER_TOP;
        if delta != 0 {
            SendMessageW(c.gutter, MSG_LINESCROLL, 0, delta as LPARAM);
            GUTTER_TOP = first;
        }
    }
}

/// C 语法高亮：只改字色（CFM_COLOR），不动背景，错误行红底不会被冲掉
fn highlight_syntax() {
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let text = get_edit_text(c.edit);
        if text.len() > 200_000 {
            return;
        }
        let mut cr = CHARRANGE { cp_min: 0, cp_max: 0 };
        SendMessageW(c.edit, MSG_EXGETSEL, 0, &mut cr as *mut _ as LPARAM);

        set_fmt(c.edit, 0, -1, CFM_COLOR, C_TEXT, 0);

        let chars: Vec<char> = text.chars().collect();
        let n = chars.len();
        let mut i = 0usize;
        let mut pos: i32 = 0;
        while i < n {
            let ch = chars[i];
            if ch == '/' && i + 1 < n && chars[i + 1] == '/' {
                let s = i;
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
                let len = ch_count(&chars[s..i].iter().collect::<String>());
                set_fmt(c.edit, pos, pos + len, CFM_COLOR, C_COM, 0);
                pos += len;
                continue;
            }
            if ch == '/' && i + 1 < n && chars[i + 1] == '*' {
                let s = i;
                i += 2;
                while i + 1 < n && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i = (i + 2).min(n);
                let len = ch_count(&chars[s..i].iter().collect::<String>());
                set_fmt(c.edit, pos, pos + len, CFM_COLOR, C_COM, 0);
                pos += len;
                continue;
            }
            if ch == '"' || ch == '\'' {
                let q = ch;
                let s = i;
                i += 1;
                while i < n {
                    if chars[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if chars[i] == q {
                        i += 1;
                        break;
                    }
                    if chars[i] == '\n' {
                        break;
                    }
                    i += 1;
                }
                let len = ch_count(&chars[s..i].iter().collect::<String>());
                let col = if q == '"' { C_STR } else { C_COM };
                set_fmt(c.edit, pos, pos + len, CFM_COLOR, col, 0);
                pos += len;
                continue;
            }
            if ch.is_ascii_digit() {
                let s = i;
                while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') {
                    i += 1;
                }
                let len = (i - s) as i32;
                set_fmt(c.edit, pos, pos + len, CFM_COLOR, C_NUM, 0);
                pos += len;
                continue;
            }
            if ch.is_alphabetic() || ch == '_' {
                let s = i;
                while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[s..i].iter().collect();
                let len = ch_count(&word);
                if KW.contains(&word.as_str()) {
                    set_fmt(c.edit, pos, pos + len, CFM_COLOR, C_KW, 0);
                }
                pos += len;
                continue;
            }
            pos += 1;
            i += 1;
        }
        SendMessageW(c.edit, EM_EXSETSEL, 0, &mut cr as *mut _ as LPARAM);
    }
}

/// 打字后 350ms 再高亮，避免每次按键全量重扫
fn schedule_highlight() {
    unsafe {
        if HL_PENDING {
            return;
        }
        HL_PENDING = true;
        if let Some(c) = &CTX {
            let h = c.hwnd;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(350));
                unsafe {
                    HL_PENDING = false;
                    PostMessageW(h, WM_APP_HL, 0, 0);
                }
            });
        }
    }
}

// ---------------- 日志点击跳转 ----------------
static mut LOG_OLD_PROC: isize = 0;

unsafe extern "system" fn log_subclass(h: HWND, m: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if m == WM_LBUTTONUP {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        ScreenToClient(h, &mut p);
        let cp = SendMessageW(
            h,
            EM_CHARFROMPOS,
            0,
            &mut p as *mut POINT as LPARAM,
        ) as i32;
        if cp >= 0 {
            let line = SendMessageW(h, EM_EXLINEFROMCHAR, 0, cp as LPARAM) as usize;
            if let Some(Some(d)) = LOG_MAP.get(line) {
                let target = CTX.as_ref().unwrap().edit;
                jump_to_line(target, d.line as i32 - 1);
                mark_line(target, d.line as i32 - 1, if d.level == 2 { RGB_RED_BG } else { RGB_YELLOW_BG });
            }
        }
    }
    CallWindowProcW(LOG_OLD_PROC, h, m, wparam, lparam)
}

// ---------------- 窗口过程 ----------------
unsafe extern "system" fn wndproc(h: HWND, m: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => {
            let hinst = GetModuleHandleW(std::ptr::null());
            LoadLibraryW(wp(&w("riched20.dll")));
            let font = CreateFontW(
                -14, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wp(&w("Consolas")),
            );
            let edit = CreateWindowExW(
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | WS_BORDER,
                wp(&w("RICHEDIT20W")),
                std::ptr::null(),
                ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN,
                0, 0, 100, 100, h, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(edit, EM_SETBKGNDCOLOR, 0, RGB_WHITE as LPARAM);
            SendMessageW(edit, MSG_SETEVENTMASK, 0, EVENTMASK_CHANGE_SCROLL as LPARAM);

            let gutter = CreateWindowExW(
                WS_CHILD | WS_VISIBLE,
                wp(&w("RICHEDIT20W")),
                std::ptr::null(),
                ES_MULTILINE | ES_READONLY,
                0, 0, 42, 100, h, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(gutter, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(gutter, EM_SETBKGNDCOLOR, 0, 0x00F0_F0F0 as LPARAM);
            SendMessageW(gutter, MSG_SETEVENTMASK, 0, 0);

            let prog = CreateWindowExW(
                WS_CHILD | WS_VISIBLE, wp(&w("msctls_progress32")), std::ptr::null(),
                0, 0, 0, 100, 6, h, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(prog, PBM_SETRANGE, 0, (100 << 16) as LPARAM);

            let log = CreateWindowExW(
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_BORDER,
                wp(&w("RICHEDIT20W")),
                std::ptr::null(),
                ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                0, 0, 100, 100, h, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(log, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(log, EM_SETBKGNDCOLOR, 0, RGB_WHITE as LPARAM);

            let status = CreateWindowExW(
                WS_CHILD | WS_VISIBLE | SS_SUNKEN, wp(&w("STATIC")), wp(&w("就绪")), SS_LEFT,
                0, 0, 100, 24, h, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(status, WM_SETFONT, font as WPARAM, 1);

            CTX = Some(Ctx { hwnd: h, edit, log, gutter, status, prog });
            LOG_OLD_PROC = SetWindowLongPtrW(log, GWLP_WNDPROC, log_subclass as isize);
            LOG_SUBCLASSED = true;

            layout(h);
            GUTTER_LINES = -1;
            refresh_gutter();
            SetFocus(edit);
            0
        }
        WM_SIZE => {
            layout(h);
            0
        }
        WM_APP_LOG => {
            if let Some(c) = &CTX {
                let lines: Vec<(String, Option<Diag>)> = {
                    let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                    let v = q.clone();
                    q.clear();
                    v
                };
                if !lines.is_empty() {
                    SendMessageW(c.log, WM_SETREDRAW, 0, 0);
                    for (text, d) in lines {
                        let (color, back) = match &d {
                            Some(x) if x.level == 2 => (RGB_RED, RGB_WHITE),
                            Some(x) if x.level == 1 => (RGB_ORANGE, RGB_WHITE),
                            _ => (0x0000_0000, RGB_WHITE),
                        };
                        append_log(c.log, &text, color, back);
                        LOG_MAP.push(d);
                    }
                    SendMessageW(c.log, WM_SETREDRAW, 1, 0);
                    InvalidateRect(c.log, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_APP_HL => {
            highlight_syntax();
            refresh_gutter();
            0
        }
        WM_APP_DONE => {
            let code = wparam as i32;
            if let Some(c) = &CTX {
                SendMessageW(c.prog, PBM_SETMARQUEE, 0, 0);
                SendMessageW(c.prog, PBM_SETPOS, if code == 0 { 100 } else { 0 }, 0);
                EnableWindow(c.hwnd, 1);
            }
            set_status(if code == 0 { "编译成功" } else { "编译失败" });
            highlight_all_in_current();
            if code != 0 {
                jump_first_error();
            }
            if RUN_AFTER_BUILD && code == 0 {
                RUN_AFTER_BUILD = false;
                run_exe();
            }
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) as u16;
            if id == 0 {
                if code == EN_CHANGE {
                    schedule_highlight();
                } else if code == EN_VSCROLL {
                    sync_gutter();
                }
                return 0;
            }
            match id {
                1 => {
                    set_edit_text(CTX.as_ref().unwrap().edit, "");
                    CUR_PATH = None;
                    set_status("未命名");
                    GUTTER_LINES = -1;
                    refresh_gutter();
                }
                2 => open_file(),
                3 => save_file(false),
                4 => save_file(true),
                10 => {
                    if CUR_PATH.is_none() {
                        save_file(false);
                    }
                    compile_async(CUR_PATH.clone(), false);
                }
                11 => {
                    if CURRENT_EXE.is_none() {
                        compile_async(CUR_PATH.clone(), true);
                    } else {
                        run_exe();
                    }
                }
                12 => {
                    if CUR_PATH.is_none() {
                        save_file(false);
                    }
                    compile_async(CUR_PATH.clone(), true);
                }
                13 => jump_first_error(),
                14 => make_async(),
                20 => {
                    if let Some(c) = &CTX {
                        SetWindowTextW(c.log, wp(&w("")));
                    }
                    LOG_MAP.clear();
                }
                30 => {
                    MessageBoxW(
                        h,
                        wp(&w("Orwell Dev-C++ · Rust 重写 · alpha\n行号栏 / C 语法高亮 / 错误行红底 / 点日志跳转\n编译走 Makefile，自带 MinGW-w64\nWin32 原生，Win7 SP1 兼容")),
                        wp(&w("关于")),
                        0,
                    );
                }
                99 => {
                    DestroyWindow(h);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(h, m, wparam, lparam),
    }
}

// 把当前文件的所有诊断行涂色
unsafe fn highlight_all_in_current() {
    let c = match &CTX {
        Some(c) => c,
        None => return,
    };
    let cur = match &CUR_PATH {
        Some(p) => basename(p),
        None => return,
    };
    for d in LOG_MAP.iter().flatten() {
        if basename(&d.file) == cur {
            let back = if d.level == 2 { RGB_RED_BG } else { RGB_YELLOW_BG };
            mark_line(c.edit, d.line as i32 - 1, back);
        }
    }
    let _ = &c;
}

unsafe fn jump_first_error() {
    let c = match &CTX {
        Some(c) => c,
        None => return,
    };
    let cur = match &CUR_PATH {
        Some(p) => basename(p),
        None => return,
    };
    for d in LOG_MAP.iter().flatten() {
        if d.level == 2 && basename(&d.file) == cur {
            jump_to_line(c.edit, d.line as i32 - 1);
            return;
        }
    }
}

/// F12：只跑 make，不动源文件、不生成 Makefile
fn make_async() {
    reset_log_ui();

    let dir: PathBuf = match unsafe { CUR_PATH.clone() } {
        Some(p) => match std::path::Path::new(&p).parent() {
            Some(d) => d.to_path_buf(),
            None => PathBuf::from("."),
        },
        None => {
            log_now("[Make] 还没有源文件，先保存了再编");
            return;
        }
    };

    if !dir.join("Makefile").exists() && !dir.join("makefile").exists() {
        log_now(&format!("[Make] {} 下找不到 Makefile / makefile", dir.display()));
        return;
    }

    run_make(dir);
}

fn run_exe() {
    unsafe {
        if let Some(p) = &CURRENT_EXE {
            let p2 = p.clone();
            let _ = Command::new(&p2).spawn();
            set_status(&format!("运行 {p2}"));
            log_now(&format!("[Run] {p2}"));
        }
    }
}

fn main() {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let class_name = w("OrwellRustMain");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(wndproc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: 0,
            h_cursor: 0,
            hbr_background: COLOR_WINDOW as HBRUSH,
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&wc);
        let menu = build_menu();
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            wp(&w("Orwell Dev-C++ (Rust)")),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            CW_USEDEFAULT, CW_USEDEFAULT, 960, 720, 0, menu, hinst, std::ptr::null_mut(),
        );
        if hwnd == 0 {
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let ret = GetMessageW(&mut msg, 0, 0, 0);
            if ret <= 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
