// Orwell Dev-C++ —— Rust 重写 · 1.0 alpha
// 标签页 / 查找替换 / 工程自动收源 / GBK-UTF8 编码 / Makefile 编译 / 行号 + 语法高亮 / 报错红底跳转
// Win32 原生 + RICHEDIT20W，目标 Win7 SP1 + MinGW-w64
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
    ai_log: HWND,
    ai_in: HWND,
    ai_btn: HWND,
    band: HWND,
    tab_edit: HWND,
    tab_left: HWND,
    tab_msg: HWND,
    tree: HWND,
    lv_msg: HWND,
    split_left: HWND,
    split_bottom: HWND,
}

// ---------------- AI 侧边栏 ----------------
const WM_APP_AI: u32 = WM_USER + 105;
const SW_HIDE: i32 = 0;
const AI_PANEL_W: i32 = 330;
static mut AI_SHOWN: bool = false;
// (文本, 颜色, 是否断行)；流式增量断行为 false
static AI_QUEUE: Mutex<Vec<(String, u32, bool)>> = Mutex::new(Vec::new());

static mut CTX: Option<Ctx> = None;
static mut CUR_PATH: Option<String> = None;
static mut CURRENT_EXE: Option<String> = None;
static mut RUN_AFTER_BUILD: bool = false;
static mut LOG_MAP: Vec<Option<Diag>> = Vec::new();
static mut LOG_SUBCLASSED: bool = false;

static QUEUE: Mutex<Vec<(String, Option<Diag>)>> = Mutex::new(Vec::new());

// ---------------- 编码（GBK 936 / UTF-8） ----------------
#[link(name = "kernel32")]
extern "system" {
    fn MultiByteToWideChar(cp: u32, flags: u32, s: *const u8, cb: i32, out: *mut u16, cch: i32) -> i32;
    fn WideCharToMultiByte(cp: u32, flags: u32, s: *const u16, cch: i32, out: *mut u8, cb: i32, def: *const u8, used: *mut i32) -> i32;
}

fn cp936_to_str(b: &[u8]) -> String {
    if b.is_empty() {
        return String::new();
    }
    unsafe {
        let n = MultiByteToWideChar(936, 0, b.as_ptr(), b.len() as i32, std::ptr::null_mut(), 0);
        if n <= 0 {
            return String::new();
        }
        let mut w = vec![0u16; n as usize];
        MultiByteToWideChar(936, 0, b.as_ptr(), b.len() as i32, w.as_mut_ptr(), n);
        String::from_utf16_lossy(&w)
    }
}

fn str_to_cp936(s: &str) -> Vec<u8> {
    let w: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let n = WideCharToMultiByte(936, 0, w.as_ptr(), w.len() as i32, std::ptr::null_mut(), 0, std::ptr::null(), std::ptr::null_mut());
        if n <= 0 {
            return s.as_bytes().to_vec();
        }
        let mut o = vec![0u8; n as usize];
        WideCharToMultiByte(936, 0, w.as_ptr(), w.len() as i32, o.as_mut_ptr(), n, std::ptr::null(), std::ptr::null_mut());
        o
    }
}

/// 编译器输出的一行：合法 UTF-8 直接用，否则按 GBK 解
fn bytes_to_str(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(x) => x.to_string(),
        Err(_) => cp936_to_str(b),
    }
}

fn decode_file(path: &str) -> std::io::Result<(String, u16)> {
    let b = std::fs::read(path)?;
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Ok((String::from_utf8_lossy(&b[3..]).to_string(), 0));
    }
    match std::str::from_utf8(&b) {
        Ok(x) => Ok((x.to_string(), 0)),
        Err(_) => Ok((cp936_to_str(&b), 936)),
    }
}

fn encode_save(path: &str, text: &str, enc: u16) -> std::io::Result<()> {
    if enc == 0 {
        std::fs::write(path, text)
    } else {
        std::fs::write(path, str_to_cp936(text))
    }
}

// ---------------- 文档 / 标签页 ----------------
struct Doc {
    path: Option<String>,
    text: String,
    enc: u16,
}

static mut DOCS: Vec<Doc> = Vec::new();
static mut ACTIVE: usize = 0;
static mut TAB_BTNS: Vec<HWND> = Vec::new();
static mut FIND_HWND: HWND = 0;
static mut FIND_IN: HWND = 0;
static mut FIND_OUT: HWND = 0;

const TAB_BTN_BASE: usize = 200;
const MAX_TABS: usize = 9;

fn title_of(d: &Doc) -> String {
    match &d.path {
        Some(p) => basename(p),
        None => "未命名".to_string(),
    }
}

fn stash_active() {
    unsafe {
        if let Some(c) = &CTX {
            if ACTIVE < DOCS.len() {
                DOCS[ACTIVE].text = get_edit_text(c.edit);
            }
        }
    }
}

fn update_title() {
    unsafe {
        if let Some(c) = &CTX {
            let t = match DOCS.get(ACTIVE) {
                Some(d) => format!("{} - Orwell Dev-C++ (Rust)", title_of(d)),
                None => "Orwell Dev-C++ (Rust)".to_string(),
            };
            SetWindowTextW(c.hwnd, wp(&w(&t)));
        }
    }
}

fn load_active() {
    unsafe {
        if let Some(c) = &CTX {
            let t = DOCS.get(ACTIVE).map(|d| d.text.clone()).unwrap_or_default();
            set_edit_text(c.edit, &t);
            CUR_PATH = DOCS.get(ACTIVE).and_then(|d| d.path.clone());
            GUTTER_LINES = -1;
            refresh_gutter();
            highlight_syntax();
            let st = match CUR_PATH.clone() {
                Some(p) => p,
                None => "未命名".to_string(),
            };
            set_status(&st);
            update_title();
        }
    }
}

fn switch_to(i: usize) {
    unsafe {
        if i >= DOCS.len() || i == ACTIVE {
            return;
        }
        stash_active();
        ACTIVE = i;
        load_active();
        rebuild_tabs();
    }
}

fn refresh_tree() {
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        loop {
            let h = SendMessageW(c.tree, TVM_GETNEXTITEM, TVGN_CHILD as usize, 0);
            if h == 0 {
                break;
            }
            SendMessageW(c.tree, TVM_DELETEITEM, h as usize, 0);
        }
        let root = tree_add(c.tree, TVI_ROOT, "Project");
        for d in DOCS.iter() {
            if let Some(p) = &d.path {
                tree_add(c.tree, root, &basename(p));
            }
        }
    }
}

fn rebuild_tabs() {
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        SendMessageW(c.tab_edit, TCM_DELETEALLITEMS, 0, 0);
        for i in 0..DOCS.len() {
            let mut label = title_of(&DOCS[i]);
            if i == ACTIVE {
                label = format!("* {label}");
            }
            tab_add(c.tab_edit, &label);
        }
        if !DOCS.is_empty() {
            SendMessageW(c.tab_edit, TCM_SETCURSEL, ACTIVE as usize, 0);
        }
        refresh_tree();
        layout(c.hwnd);
    }
}

fn new_doc() {
    unsafe {
        stash_active();
        if DOCS.len() >= MAX_TABS {
            log_now("[Tab] 标签太多，先存盘清空");
            return;
        }
        DOCS.push(Doc { path: None, text: String::new(), enc: 0 });
        ACTIVE = DOCS.len() - 1;
        load_active();
        rebuild_tabs();
        if let Some(c) = &CTX {
            SetFocus(c.edit);
        }
    }
}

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

/// 流式增量：不补 \r\n，保持光标在同一行
unsafe fn append_raw(h: HWND, text: &str, color: u32) {
    if text.is_empty() {
        return;
    }
    SendMessageW(h, EM_SETSEL, -1isize as WPARAM, -1 as LPARAM);
    set_fmt(h, -1, -1, CFM_COLOR, color, RGB_WHITE);
    let ws = w(text);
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
            let ws = w(text);
            SendMessageW(c.status, SB_SETTEXTW, 0, ws.as_ptr() as isize);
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

fn cfg_path() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.to_path_buf()))
        .map(|d| d.join("orwell.cfg").to_string_lossy().to_string())
        .unwrap_or_else(|| "orwell.cfg".to_string())
}

/// 从 orwell.cfg 读一个键（key=value，只认行首）
fn read_cfg(name: &str, dflt: &str) -> String {
    if let Ok(t) = std::fs::read_to_string(cfg_path()) {
        for line in t.lines() {
            let l = line.trim();
            if l.starts_with('#') || l.is_empty() {
                continue;
            }
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == name {
                    return v.trim().to_string();
                }
            }
        }
    }
    dflt.to_string()
}

/// 工程自动收源：目录里所有 .c 都进 SRCS，一个都没有就用当前文件
fn collect_srcs(dir: &std::path::Path, cur: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let is_c = p
                .extension()
                .map(|x| {
                    let e = x.to_string_lossy().to_ascii_lowercase();
                    e == "c" || e == "cpp" || e == "cc" || e == "cxx"
                })
                .unwrap_or(false);
            if is_c {
                if let Some(n) = p.file_name() {
                    v.push(n.to_string_lossy().to_string());
                }
            }
        }
    }
    v.sort();
    if v.is_empty() {
        v.push(cur.to_string());
    }
    v
}

/// 没有 Makefile 就自动生成一个（SRCS 收全目录 .c，CFLAGS 读 orwell.cfg）
fn ensure_makefile(dir: &std::path::Path, src_name: &str, target: &str) -> Result<bool, String> {
    let mk = dir.join("Makefile");
    if mk.exists() {
        return Ok(false);
    }
    let cflags = read_cfg("CFLAGS", "-std=gnu99 -O2");
    let ldflags = read_cfg("LDFLAGS", "");
    let srcs_v = collect_srcs(dir, src_name);
    let has_cpp = srcs_v.iter().any(|s| {
        let l = s.to_ascii_lowercase();
        l.ends_with(".cpp") || l.ends_with(".cc") || l.ends_with(".cxx")
    });
    let srcs = srcs_v.join(" ");
    let text = if has_cpp {
        let cxxflags = read_cfg("CXXFLAGS", "-std=gnu++17 -O2");
        format!(
            "# 由 Rust Dev-C++ 自动生成（C++ 实验模式）\n# 只生成一次；要改就改这个文件，或改 orwell.cfg\nCXX ?= g++\nCXXFLAGS := {cxxflags}\nLDFLAGS := {ldflags} -lstdc++\nTARGET := {target}\nSRCS := {srcs}\n\nall: $(TARGET)\n\n$(TARGET): $(SRCS)\n\t$(CXX) $(CXXFLAGS) -o $@ $^ $(LDFLAGS)\n\nclean:\n\trm -f $(TARGET) *.o\n"
        )
    } else {
        format!(
            "# 由 Rust Dev-C++ 自动生成\n# 只生成一次；要改就改这个文件，或改 orwell.cfg\nCC ?= gcc\nCFLAGS := {cflags}\nLDFLAGS := {ldflags}\nTARGET := {target}\nSRCS := {srcs}\n\nall: $(TARGET)\n\n$(TARGET): $(SRCS)\n\t$(CC) $(CFLAGS) -o $@ $^ $(LDFLAGS)\n\nclean:\n\trm -f $(TARGET) *.o\n"
        )
    };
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
                        let mut rd = BufReader::new(so);
                        loop {
                            let mut buf: Vec<u8> = Vec::new();
                            match rd.read_until(b'\n', &mut buf) {
                                Ok(0) => break,
                                Ok(_) => {
                                    while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
                                        buf.pop();
                                    }
                                    let line = bytes_to_str(&buf);
                                    let d = parse_diag(&line);
                                    push_log(line, d);
                                    unsafe { PostMessageW(h, WM_APP_LOG, 0, 0) };
                                }
                                Err(_) => break,
                            }
                        }
                    }));
                }
                if let Some(se) = child.stderr.take() {
                    let h = hwnd;
                    readers.push(std::thread::spawn(move || {
                        let mut rd = BufReader::new(se);
                        loop {
                            let mut buf: Vec<u8> = Vec::new();
                            match rd.read_until(b'\n', &mut buf) {
                                Ok(0) => break,
                                Ok(_) => {
                                    while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
                                        buf.pop();
                                    }
                                    let line = bytes_to_str(&buf);
                                    let d = parse_diag(&line);
                                    push_log(line, d);
                                    unsafe { PostMessageW(h, WM_APP_LOG, 0, 0) };
                                }
                                Err(_) => break,
                            }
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
        match decode_file(&path) {
            Ok((text, enc)) => {
                stash_active();
                if DOCS.len() >= MAX_TABS {
                    log_now("[Tab] 标签太多，先存盘清空");
                    return;
                }
                DOCS.push(Doc { path: Some(path.clone()), text, enc });
                ACTIVE = DOCS.len() - 1;
                load_active();
                rebuild_tabs();
                log_now(&format!("[Open] {path}  enc={}", if enc == 0 { "utf8" } else { "gbk" }));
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
        let enc = DOCS.get(ACTIVE).map(|d| d.enc).unwrap_or(0);
        if let Err(e) = encode_save(&p, &text, enc) {
            MessageBoxW(
                hwnd,
                wp(&w(&format!("保存失败:\r\n{e}"))),
                wp(&w("错误")),
                MB_ICONERROR,
            );
        } else {
            CUR_PATH = Some(p.clone());
            if let Some(d) = DOCS.get_mut(ACTIVE) {
                d.path = Some(p.clone());
                d.text = text.clone();
            }
            set_status(&p);
            update_title();
            rebuild_tabs();
            log_now(&format!("[Save] {p}"));
        }
    }
}

// ---------------- 菜单（照 Orwell Dev-C++ 5.11 的 MainMenu 逐项誊写）----------------
pub struct MItem { pub lvl: u8, pub cap: &'static str, pub acc: &'static str, pub id: usize }
pub static MENU_ITEMS: &[MItem] = &[
    MItem { lvl: 0, cap: "&File", acc: "", id: 0 },
    MItem { lvl: 1, cap: "New", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Source File", acc: "Ctrl+N", id: 1 },
    MItem { lvl: 2, cap: "&Project...", acc: "", id: 0 },
    MItem { lvl: 2, cap: "-", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Template...", acc: "", id: 0 },
    MItem { lvl: 2, cap: "-", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Class...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Open project or file...", acc: "Ctrl+O", id: 2 },
    MItem { lvl: 1, cap: "&Save", acc: "Ctrl+S", id: 3 },
    MItem { lvl: 1, cap: "Save &As", acc: "", id: 4 },
    MItem { lvl: 1, cap: "Save project as...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Save A&ll", acc: "Shift+Ctrl+S", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Close", acc: "Ctrl+W", id: 98 },
    MItem { lvl: 1, cap: "Close Project", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Close All", acc: "Shift+Ctrl+W", id: 98 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Properties", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Import", acc: "", id: 0 },
    MItem { lvl: 2, cap: "MS Visual C++ project", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Export", acc: "", id: 0 },
    MItem { lvl: 2, cap: "to &HTML", acc: "", id: 0 },
    MItem { lvl: 2, cap: "to &RTF", acc: "", id: 0 },
    MItem { lvl: 2, cap: "to &Tex", acc: "", id: 0 },
    MItem { lvl: 2, cap: "-", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Project to HTML", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Print", acc: "Ctrl+P", id: 0 },
    MItem { lvl: 1, cap: "Prin&ter Setup...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Clear History", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "E&xit Dev-C++", acc: "Alt+s", id: 99 },
    MItem { lvl: 0, cap: "&Edit", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Undo", acc: "Ctrl+Z", id: 0 },
    MItem { lvl: 1, cap: "&Redo", acc: "Ctrl+Y", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "C&ut", acc: "Ctrl+X", id: 0 },
    MItem { lvl: 1, cap: "&Copy", acc: "Ctrl+C", id: 0 },
    MItem { lvl: 1, cap: "&Paste", acc: "Ctrl+V", id: 0 },
    MItem { lvl: 1, cap: "&Select All", acc: "Ctrl+A", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Insert", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Date/Time", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Comment Header", acc: "", id: 0 },
    MItem { lvl: 2, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Toggle Bookmarks", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Goto Bookmark", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Comment", acc: "Ctrl+¾", id: 0 },
    MItem { lvl: 1, cap: "Uncomment", acc: "Ctrl+¼", id: 0 },
    MItem { lvl: 1, cap: "Toggle Comment", acc: "Ctrl+¿", id: 0 },
    MItem { lvl: 1, cap: "Toggle Inline Comment", acc: "Ctrl+º", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Indent", acc: "	", id: 0 },
    MItem { lvl: 1, cap: "Unindent", acc: "Shift+	", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Collapse All", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Uncollapse All", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Duplicate Line", acc: "Ctrl+E", id: 0 },
    MItem { lvl: 1, cap: "Delete Line", acc: "Ctrl+D", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "actMoveSelUp", acc: "Shift+Ctrl+&", id: 0 },
    MItem { lvl: 1, cap: "actMoveSelDown", acc: "Shift+Ctrl+(", id: 0 },
    MItem { lvl: 0, cap: "&Search", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Find", acc: "Ctrl+F", id: 5 },
    MItem { lvl: 1, cap: "Fin&d in all Files", acc: "Shift+Ctrl+F", id: 0 },
    MItem { lvl: 1, cap: "&Replace", acc: "Ctrl+R", id: 5 },
    MItem { lvl: 1, cap: "Replace All", acc: "Shift+Ctrl+R", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Search Again", acc: "r", id: 0 },
    MItem { lvl: 1, cap: "Search Again Backwards", acc: "Shift+r", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Incremental Search", acc: "Ctrl+I", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Goto function", acc: "Shift+Ctrl+G", id: 0 },
    MItem { lvl: 1, cap: "&Go to line...", acc: "Ctrl+G", id: 0 },
    MItem { lvl: 0, cap: "&View", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Project Manager", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Statusbar", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Toolbars", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Main", acc: "", id: 0 },
    MItem { lvl: 2, cap: "Edit", acc: "", id: 0 },
    MItem { lvl: 2, cap: "Search", acc: "", id: 0 },
    MItem { lvl: 2, cap: "-", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Project", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Compile and Run", acc: "", id: 0 },
    MItem { lvl: 2, cap: "Compilers", acc: "", id: 0 },
    MItem { lvl: 2, cap: "-", acc: "", id: 0 },
    MItem { lvl: 2, cap: "&Specials", acc: "", id: 0 },
    MItem { lvl: 2, cap: "-", acc: "", id: 0 },
    MItem { lvl: 2, cap: "Classes", acc: "", id: 0 },
    MItem { lvl: 1, cap: "To-Do list...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Move To Other View", acc: "Ctrl+M", id: 0 },
    MItem { lvl: 1, cap: "&Swap Header/Source", acc: "Ctrl+Q", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Floating Project Manager", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Floating &Report window", acc: "", id: 0 },
    MItem { lvl: 0, cap: "&Project", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&New Unit", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Add file...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Remove file...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Options...", acc: "Ctrl+H", id: 0 },
    MItem { lvl: 0, cap: "E&xecute", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Compile", acc: "x", id: 10 },
    MItem { lvl: 1, cap: "&Run", acc: "y", id: 11 },
    MItem { lvl: 1, cap: "Compile && Run", acc: "z", id: 12 },
    MItem { lvl: 1, cap: "R&ebuild All", acc: "{", id: 14 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Syntax Check", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Syntax Check Current File", acc: "Ctrl+x", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Parameters...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Edit &Makefile", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "C&lean", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Profile analysis", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Delete Profiling information", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Goto Breakpoint", acc: "q", id: 0 },
    MItem { lvl: 1, cap: "Toggle Breakpoint", acc: "s", id: 0 },
    MItem { lvl: 1, cap: "&Debug", acc: "t", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Stop execution", acc: "u", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Jump to first error", acc: "", id: 13 },
    MItem { lvl: 1, cap: "Clear build log", acc: "", id: 20 },
    MItem { lvl: 0, cap: "&Tools", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Compiler Options...", acc: "", id: 60 },
    MItem { lvl: 1, cap: "&Environment Options...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "E&ditor Options...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Configure &Shortcuts", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Configure &Tools...", acc: "", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "actPackageManager", acc: "", id: 0 },
    MItem { lvl: 0, cap: "AStyle", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Format Current File", acc: "Shift+Ctrl+A", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Formatting Options", acc: "", id: 0 },
    MItem { lvl: 0, cap: "&Window", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Close All", acc: "Shift+Ctrl+W", id: 98 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Full screen mode", acc: "Ctrl+z", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&Next", acc: "Ctrl+	", id: 0 },
    MItem { lvl: 1, cap: "&Previous", acc: "Shift+Ctrl+	", id: 0 },
    MItem { lvl: 1, cap: "-", acc: "", id: 0 },
    MItem { lvl: 1, cap: "&List...", acc: "", id: 0 },
    MItem { lvl: 0, cap: "&Help", acc: "", id: 0 },
    MItem { lvl: 1, cap: "Help", acc: "p", id: 0 },
    MItem { lvl: 1, cap: "Tips", acc: "", id: 0 },
    MItem { lvl: 1, cap: "About...", acc: "", id: 30 },
    MItem { lvl: 1, cap: "Donate :)", acc: "", id: 0 },
    MItem { lvl: 0, cap: "AI Assistant", acc: "Ctrl+I", id: 70 },
];


fn build_menu() -> HMENU {
    unsafe {
        let mb = CreateMenu();
        let mut stack: Vec<(u8, HMENU)> = Vec::new();
        let n = MENU_ITEMS.len();
        for i in 0..n {
            let it = &MENU_ITEMS[i];
            let has_child = i + 1 < n && MENU_ITEMS[i + 1].lvl > it.lvl;
            while let Some(&(l, _h)) = stack.last() {
                if l >= it.lvl { stack.pop(); } else { break; }
            }
            let mut cap = it.cap.to_string();
            if cap != "-" {
                cap = cap.replace('&', "");
                if !it.acc.is_empty() {
                    cap.push('\t');
                    cap.push_str(it.acc);
                }
            }
            let parent = if it.lvl == 0 { mb } else { stack.last().map(|x| x.1).unwrap_or(mb) };
            if has_child {
                let sub = CreatePopupMenu();
                let cs = w(&cap);
                AppendMenuW(parent, MF_POPUP, sub as usize, cs.as_ptr());
                stack.push((it.lvl, sub));
            } else if cap == "-" {
                AppendMenuW(parent, MF_SEPARATOR, 0, std::ptr::null());
            } else {
                let flags = if it.id == 0 { MF_STRING | MF_GRAYED } else { MF_STRING };
                let cs = w(&cap);
                AppendMenuW(parent, flags, it.id, cs.as_ptr());
            }
        }
        mb
    }
}

// ---------------- 5.11 版式常数与原版控件 ----------------
const H_BAND: i32 = 56;
const W_LEFT: i32 = 193;
const H_MSG: i32 = 183;
const H_STATUS: i32 = 20;
const W_SPLIT: i32 = 4;
const TAB_HEAD: i32 = 24;

const CBS_DROPDOWNLIST: u32 = 0x3;
const BS_PUSHBUTTON: u32 = 0x0;
const SS_ETCHEDVERT: u32 = 0x20;
const LVS_REPORT: u32 = 0x1;
const SBARS_SIZEGRIP: u32 = 0x100;
const TVS_HASLINES: u32 = 0x2;
const TVS_LINESATROOT: u32 = 0x4;
const TVS_HASBUTTONS: u32 = 0x1;

const TCM_GETCURSEL: u32 = 0x130B;
const TCM_INSERTITEMW: u32 = 0x133E;
const TCM_SETCURSEL: u32 = 0x130C;
const TCM_DELETEALLITEMS: u32 = 0x1309;
const TCN_SELCHANGE: i32 = -551;
const LVM_INSERTCOLUMNW: u32 = 0x1061;
const LVM_INSERTITEMW: u32 = 0x104D;
const LVM_DELETEALLITEMS: u32 = 0x1009;
const TVM_INSERTITEMW: u32 = 0x1132;
const TVM_GETNEXTITEM: u32 = 0x110A;
const TVM_DELETEITEM: u32 = 0x1101;
const TVGN_CHILD: u32 = 4;
const SB_SETPARTS: u32 = 0x0404;
const SB_SETTEXTW: u32 = 0x040B;
const TVI_ROOT: isize = -0x10000;
const TVI_LAST: isize = -0xFFFE;

#[repr(C)]
struct INITCOMMONCONTROLSEX { dw_size: u32, dw_icc: u32 }
#[repr(C)]
// 注意：TCITEMW 里 dwState / dwStateMask 是 LPARAM（x64 下 8 字节），
// 不是 DWORD。写成 u32 会让 pszText 偏 8 字节，控件去读一个整数当指针 → 启动就 0xC0000005。
#[repr(C)]
struct TCITEMW {
    mask: u32,
    _pad0: u32,
    state: isize,
    state_mask: isize,
    text: *mut u16,
    cch: i32,
    image: i32,
    sel_image: i32,
    children: i32,
    lparam: isize,
}
#[repr(C)]
struct NMHDR444 { from: isize, id: usize, code: u32 }
#[repr(C)]
struct LVCOLUMNW { mask: u32, fmt: i32, cx: i32, text: *mut u16, cch: i32, sub: i32, image: i32, order: i32, cx_min: i32, cx_def: i32, cx_ideal: i32 }
#[repr(C)]
struct LVITEMW { mask: u32, i_item: i32, i_sub: i32, state: u32, state_mask: u32, text: *mut u16, cch: i32, image: i32, lparam: isize, indent: i32, group: i32, cols: i32, pcols: *mut u32, pcolfmt: *mut i32, group_id: i32 }
#[repr(C)]
struct TVITEMW { mask: u32, hitem: isize, state: u32, state_mask: u32, text: *mut u16, cch: i32, image: i32, sel_image: i32, children: i32, lparam: isize }
#[repr(C)]
struct TVINSERTSTRUCTW { parent: isize, after: isize, item: TVITEMW }

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(p: *const INITCOMMONCONTROLSEX) -> i32;
}

pub struct TB444 { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub kind: u8, pub cap: &'static str }
pub static TB_ITEMS: &[TB444] = &[
    TB444 { x: 11, y: 2, w: 23, h: 22, kind: 0, cap: "N" },
    TB444 { x: 34, y: 2, w: 23, h: 22, kind: 0, cap: "O" },
    TB444 { x: 57, y: 2, w: 23, h: 22, kind: 0, cap: "S" },
    TB444 { x: 80, y: 2, w: 23, h: 22, kind: 0, cap: "SA" },
    TB444 { x: 103, y: 2, w: 23, h: 22, kind: 0, cap: "X" },
    TB444 { x: 126, y: 2, w: 23, h: 22, kind: 0, cap: "XA" },
    TB444 { x: 149, y: 2, w: 8, h: 22, kind: 1, cap: "" },
    TB444 { x: 157, y: 2, w: 23, h: 22, kind: 0, cap: "P" },
    TB444 { x: 464, y: 2, w: 23, h: 22, kind: 0, cap: "C" },
    TB444 { x: 487, y: 2, w: 23, h: 22, kind: 0, cap: "R" },
    TB444 { x: 510, y: 2, w: 23, h: 22, kind: 0, cap: "CR" },
    TB444 { x: 533, y: 2, w: 23, h: 22, kind: 0, cap: "RB" },
    TB444 { x: 556, y: 2, w: 8, h: 22, kind: 1, cap: "" },
    TB444 { x: 564, y: 2, w: 23, h: 22, kind: 0, cap: "D" },
    TB444 { x: 587, y: 2, w: 8, h: 22, kind: 1, cap: "" },
    TB444 { x: 595, y: 2, w: 23, h: 22, kind: 0, cap: "#" },
    TB444 { x: 618, y: 2, w: 8, h: 22, kind: 1, cap: "" },
    TB444 { x: 626, y: 2, w: 23, h: 22, kind: 0, cap: "PA" },
    TB444 { x: 649, y: 2, w: 23, h: 22, kind: 0, cap: "PI" },
    TB444 { x: 373, y: 2, w: 23, h: 22, kind: 0, cap: "+" },
    TB444 { x: 396, y: 2, w: 23, h: 22, kind: 0, cap: "-" },
    TB444 { x: 419, y: 2, w: 8, h: 22, kind: 1, cap: "" },
    TB444 { x: 427, y: 2, w: 23, h: 22, kind: 0, cap: "O" },
    TB444 { x: 196, y: 2, w: 23, h: 22, kind: 0, cap: "U" },
    TB444 { x: 219, y: 2, w: 23, h: 22, kind: 0, cap: "R" },
    TB444 { x: 256, y: 2, w: 23, h: 22, kind: 0, cap: "F" },
    TB444 { x: 279, y: 2, w: 23, h: 22, kind: 0, cap: "RP" },
    TB444 { x: 302, y: 2, w: 8, h: 22, kind: 1, cap: "" },
    TB444 { x: 310, y: 2, w: 23, h: 22, kind: 0, cap: "FN" },
    TB444 { x: 333, y: 2, w: 23, h: 22, kind: 0, cap: "GL" },
    TB444 { x: 11, y: 30, w: 23, h: 22, kind: 0, cap: "I" },
    TB444 { x: 34, y: 30, w: 23, h: 22, kind: 0, cap: "BM" },
    TB444 { x: 57, y: 30, w: 23, h: 22, kind: 0, cap: "G" },
    TB444 { x: 95, y: 30, w: 350, h: 21, kind: 2, cap: "" },
    TB444 { x: 445, y: 30, w: 350, h: 21, kind: 2, cap: "" },
    TB444 { x: 686, y: 2, w: 250, h: 21, kind: 2, cap: "" },
];


pub static TB_IDS: &[usize] = &[1, 2, 3, 3, 98, 98, 0, 0, 10, 11, 12, 14, 0, 0, 0, 99, 0, 0, 0, 0, 0, 0, 60, 0, 0, 5, 5, 0, 5, 5, 0, 0, 0, 0, 0, 0];

unsafe fn tab_add(tab: HWND, text: &str) {
    let ws = w(text);
    let mut it2 = TCITEMW {
        mask: 1, // TCIF_TEXT
        _pad0: 0,
        state: 0,
        state_mask: 0,
        text: ws.as_ptr() as *mut u16,
        cch: ws.len() as i32,
        image: -1,
        sel_image: -1,
        children: 0,
        lparam: 0,
    };
    SendMessageW(tab, TCM_INSERTITEMW, (-1i32) as usize, &mut it2 as *mut TCITEMW as isize);
}

unsafe fn tree_add(tree: HWND, parent: isize, text: &str) -> isize {
    let ws = w(text);
    let mut tv = TVINSERTSTRUCTW {
        parent,
        after: TVI_LAST,
        item: TVITEMW {
            mask: 1,
            hitem: 0,
            state: 0,
            state_mask: 0,
            text: ws.as_ptr() as *mut u16,
            cch: ws.len() as i32,
            image: 0,
            sel_image: 0,
            children: 0,
            lparam: 0,
        },
    };
    SendMessageW(tree, TVM_INSERTITEMW, 0, &mut tv as *mut TVINSERTSTRUCTW as isize)
}

unsafe fn lv_col(lv: HWND, i: i32, text: &str, cx: i32) {
    let ws = w(text);
    let mut c = LVCOLUMNW {
        mask: 1 | 2 | 4,
        fmt: 0,
        cx,
        text: ws.as_ptr() as *mut u16,
        cch: ws.len() as i32,
        sub: i,
        image: 0,
        order: 0,
        cx_min: 0,
        cx_def: 0,
        cx_ideal: 0,
    };
    SendMessageW(lv, LVM_INSERTCOLUMNW, i as usize, &mut c as *mut LVCOLUMNW as isize);
}

unsafe fn lv_row(lv: HWND, row: i32, text: &str) {
    let ws = w(text);
    let mut it = LVITEMW {
        mask: 1,
        i_item: row,
        i_sub: 0,
        state: 0,
        state_mask: 0,
        text: ws.as_ptr() as *mut u16,
        cch: ws.len() as i32,
        image: 0,
        lparam: 0,
        indent: 0,
        group: 0,
        cols: 0,
        pcols: std::ptr::null_mut(),
        pcolfmt: std::ptr::null_mut(),
        group_id: 0,
    };
    SendMessageW(lv, LVM_INSERTITEMW, 0, &mut it as *mut LVITEMW as isize);
}

// ---------------- 布局（照 5.11 的 ClientWidth 999 / ClientHeight 680 折算）----------------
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
        let msg_top = ch - H_STATUS - H_MSG;
        let body_top = H_BAND;
        let body_h = msg_top - body_top;
        SetWindowPos(c.band, 0, 0, 0, cw, H_BAND, 0);
        SetWindowPos(c.tab_left, 0, 0, body_top, W_LEFT, body_h, 0);
        SetWindowPos(c.split_left, 0, W_LEFT, body_top, W_SPLIT, body_h, 0);
        let ai = if AI_SHOWN { AI_PANEL_W } else { 0 };
        let ex = W_LEFT + W_SPLIT;
        let ew = cw - ex - ai;
        SetWindowPos(c.tab_edit, 0, ex, body_top, ew, body_h, 0);
        let inner_h = body_h - TAB_HEAD - 6;
        SetWindowPos(c.gutter, 0, 6, TAB_HEAD, 44, inner_h, 0);
        SetWindowPos(c.edit, 0, 52, TAB_HEAD, ew - 58, inner_h, 0);
        SetWindowPos(c.split_bottom, 0, 0, msg_top - 3, cw, 3, 0);
        SetWindowPos(c.tab_msg, 0, 0, msg_top, cw, H_MSG, 0);
        SetWindowPos(c.lv_msg, 0, 4, TAB_HEAD, cw - 12, H_MSG - TAB_HEAD - 6, 0);
        SetWindowPos(c.log, 0, 4, TAB_HEAD, cw - 12, H_MSG - TAB_HEAD - 6, 0);
        SetWindowPos(c.prog, 0, 8, TAB_HEAD + 40, 144, 24, 0);
        SetWindowPos(c.status, 0, 0, ch - H_STATUS, cw, H_STATUS, 0);
        if AI_SHOWN {
            let x = ex + ew + 2;
            SetWindowPos(c.ai_log, 0, x, body_top, AI_PANEL_W - 6, body_h - 96, 0);
            SetWindowPos(c.ai_in, 0, x, body_top + body_h - 90, AI_PANEL_W - 6, 56, 0);
            SetWindowPos(c.ai_btn, 0, x + AI_PANEL_W - 96, body_top + body_h - 30, 92, 28, 0);
        }
    }
}

// ---------------- 行号 + 语法高亮 ----------------
const WM_NOTIFY: u32 = 0x004E;
const WM_SETREDRAW: u32 = 0x000B;
const MF_GRAYED: u32 = 0x0000_0001;
const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
const SS_ETCHEDHORZ: u32 = 0x10;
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
const C_KW: u32 = 0x00A0_0000;   // BGR 蓝
const C_STR: u32 = 0x0015_15A3;  // 暗红
const C_COM: u32 = 0x0000_8000;  // 绿
const C_NUM: u32 = 0x0080_0080;  // 紫
const C_PRE: u32 = 0x0080_0000;  // 蓝紫（预处理）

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

/// 刷新左侧行号（行数没变就不动，避免每次敲键都重建万字串）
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

/// 编辑区滚了就按行差滚行号栏，保持两边首行对齐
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

/// C 语法高亮：只改字色（CFM_COLOR），不动背景，所以错误行的红底不会被冲掉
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

        // 先全刷回黑字
        set_fmt(c.edit, 0, -1, CFM_COLOR, C_TEXT, 0);

        let chars: Vec<char> = text.chars().collect();
        let n = chars.len();
        let mut i = 0usize;
        let mut pos: i32 = 0;
        while i < n {
            let ch = chars[i];
            // 行注释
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
            // 块注释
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
            // 字符串 / 字符常量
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
            // 数字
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
            // 标识符 / 关键字
            if ch.is_alphabetic() || ch == '_' {
                let s = i;
                while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[s..i].iter().collect();
                let len = ch_count(&word);
                let col = if KW.contains(&word.as_str()) {
                    C_KW
                } else if word.starts_with('#') {
                    C_PRE
                } else {
                    C_TEXT
                };
                if col != C_TEXT {
                    set_fmt(c.edit, pos, pos + len, CFM_COLOR, col, 0);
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

/// 打字后 350ms 再高亮，避免每次按键都全量重扫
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
            let icc = INITCOMMONCONTROLSEX { dw_size: 8, dw_icc: 0x1 | 0x2 | 0x4 | 0x8 | 0x20 };
            InitCommonControlsEx(&icc);
            // 5.11 主窗体字体：MS Sans Serif -11（TextHeight 13）
            let font = CreateFontW(-11, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wp(&w("MS Sans Serif")));

            // ---- 顶部工具条带（原版 TControlBar，高 56，两排）----
            let band = CreateWindowExW(
                0,
                wp(&w("STATIC")),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | SS_LEFT,
                0, 0, 999, H_BAND, h, 400, hinst, std::ptr::null_mut(),
            );
            for (i, t) in TB_ITEMS.iter().enumerate() {
                let (cls, style) = match t.kind {
                    2 => ("COMBOBOX", CBS_DROPDOWNLIST | WS_VSCROLL),
                    1 => ("STATIC", SS_ETCHEDVERT),
                    _ => ("BUTTON", BS_PUSHBUTTON),
                };
                let ctl = CreateWindowExW(
                    0,
                    wp(&w(cls)),
                    wp(&w(t.cap)),
                    WS_CHILD | WS_VISIBLE | style,
                    t.x, t.y, t.w, t.h, band, (500 + i) as isize, hinst, std::ptr::null_mut(),
                );
                SendMessageW(ctl, WM_SETFONT, font as WPARAM, 1);
            }

            // ---- 左侧 TPageControl（Project / Classes / Debug）----
            let tab_left = CreateWindowExW(
                0, wp(&w("SysTabControl32")), std::ptr::null(),
                WS_CHILD | WS_VISIBLE, 0, H_BAND, W_LEFT, 418, h, 201, hinst, std::ptr::null_mut(),
            );
            SendMessageW(tab_left, WM_SETFONT, font as WPARAM, 1);
            tab_add(tab_left, "Project");
            tab_add(tab_left, "Classes");
            tab_add(tab_left, "Debug");
            let tree = CreateWindowExW(
                WS_EX_CLIENTEDGE, wp(&w("SysTreeView32")), std::ptr::null(),
                WS_CHILD | WS_VISIBLE | TVS_HASLINES | TVS_LINESATROOT | TVS_HASBUTTONS,
                2, TAB_HEAD, W_LEFT - 8, 300, tab_left, 210, hinst, std::ptr::null_mut(),
            );
            SendMessageW(tree, WM_SETFONT, font as WPARAM, 1);

            let split_left = CreateWindowExW(
                0, wp(&w("STATIC")), std::ptr::null(),
                WS_CHILD | WS_VISIBLE | SS_ETCHEDVERT,
                W_LEFT, H_BAND, W_SPLIT, 418, h, 204, hinst, std::ptr::null_mut(),
            );

            // ---- 中间编辑器 TPageControl（原版这里也是 TSynEdit 页签）----
            let tab_edit = CreateWindowExW(
                0, wp(&w("SysTabControl32")), std::ptr::null(),
                WS_CHILD | WS_VISIBLE, W_LEFT + W_SPLIT, H_BAND, 800, 418, h, 200, hinst, std::ptr::null_mut(),
            );
            SendMessageW(tab_edit, WM_SETFONT, font as WPARAM, 1);

            let gutter = CreateWindowExW(
                WS_CHILD | WS_VISIBLE,
                wp(&w("RICHEDIT20W")),
                std::ptr::null(),
                ES_MULTILINE | ES_READONLY,
                4, TAB_HEAD, 44, 300, tab_edit, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(gutter, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(gutter, EM_SETBKGNDCOLOR, 0, 0x00F0_F0F0 as LPARAM);
            SendMessageW(gutter, MSG_SETEVENTMASK, 0, 0);

            let edit = CreateWindowExW(
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL,
                wp(&w("RICHEDIT20W")),
                std::ptr::null(),
                ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN,
                48, TAB_HEAD, 400, 300, tab_edit, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(edit, EM_SETBKGNDCOLOR, 0, RGB_WHITE as LPARAM);
            SendMessageW(edit, MSG_SETEVENTMASK, 0, EVENTMASK_CHANGE_SCROLL as LPARAM);

            // ---- 底部 MessageControl（6 页：Compiler / Resource / Compile log / Debugging / Find results / Close）----
            let split_bottom = CreateWindowExW(
                0, wp(&w("STATIC")), std::ptr::null(),
                WS_CHILD | WS_VISIBLE | SS_ETCHEDHORZ,
                0, 474, 999, 3, h, 205, hinst, std::ptr::null_mut(),
            );
            let tab_msg = CreateWindowExW(
                0, wp(&w("SysTabControl32")), std::ptr::null(),
                WS_CHILD | WS_VISIBLE, 0, 477, 999, H_MSG, h, 202, hinst, std::ptr::null_mut(),
            );
            SendMessageW(tab_msg, WM_SETFONT, font as WPARAM, 1);
            tab_add(tab_msg, "Compiler");
            tab_add(tab_msg, "Resource");
            tab_add(tab_msg, "Compile log");
            tab_add(tab_msg, "Debugging");
            tab_add(tab_msg, "Find results");
            tab_add(tab_msg, "Close");

            let lv_msg = CreateWindowExW(
                WS_EX_CLIENTEDGE, wp(&w("SysListView32")), std::ptr::null(),
                WS_CHILD | WS_VISIBLE | LVS_REPORT,
                4, TAB_HEAD, 900, 140, tab_msg, 211, hinst, std::ptr::null_mut(),
            );
            SendMessageW(lv_msg, WM_SETFONT, font as WPARAM, 1);
            lv_col(lv_msg, 0, "Message", 520);
            lv_col(lv_msg, 1, "File", 300);
            lv_col(lv_msg, 2, "Line", 60);

            let prog = CreateWindowExW(
                WS_CHILD, wp(&w("msctls_progress32")), std::ptr::null(),
                0, 8, TAB_HEAD + 40, 144, 24, tab_msg, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(prog, PBM_SETRANGE, 0, (100 << 16) as LPARAM);

            let log = CreateWindowExW(
                WS_CHILD | WS_VSCROLL,
                wp(&w("RICHEDIT20W")),
                std::ptr::null(),
                ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                4, TAB_HEAD, 900, 140, tab_msg, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(log, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(log, EM_SETBKGNDCOLOR, 0, RGB_WHITE as LPARAM);

            // ---- 状态栏（4 段，和原版一样）----
            let status = CreateWindowExW(
                0, wp(&w("msctls_statusbar32")), wp(&w("就绪")),
                WS_CHILD | WS_VISIBLE | SBARS_SIZEGRIP,
                0, 660, 999, H_STATUS, h, 203, hinst, std::ptr::null_mut(),
            );
            SendMessageW(status, WM_SETFONT, font as WPARAM, 1);
            let parts: [i32; 4] = [200, 500, 740, -1];
            SendMessageW(status, SB_SETPARTS, 4, parts.as_ptr() as isize);

            // ---- AI 侧边栏（本作新增，默认隐藏）----
            let ai_log = CreateWindowExW(
                WS_CHILD | WS_VSCROLL | WS_BORDER,
                wp(&w("RICHEDIT20W")),
                std::ptr::null(),
                ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                0, 0, 100, 100, h, 0, hinst, std::ptr::null_mut(),
            );
            SendMessageW(ai_log, WM_SETFONT, font as WPARAM, 1);
            SendMessageW(ai_log, EM_SETBKGNDCOLOR, 0, 0x00FA_F8F0 as LPARAM);

            let ai_in = CreateWindowExW(
                WS_CHILD | ES_MULTILINE | ES_AUTOVSCROLL | WS_BORDER,
                wp(&w("EDIT")),
                std::ptr::null(),
                ES_WANTRETURN,
                0, 0, 100, 52, h, 402, hinst, std::ptr::null_mut(),
            );
            SendMessageW(ai_in, WM_SETFONT, font as WPARAM, 1);

            let ai_btn = CreateWindowExW(
                WS_CHILD,
                wp(&w("BUTTON")),
                wp(&w("发送")),
                0,
                0, 0, 90, 28, h, 401, hinst, std::ptr::null_mut(),
            );
            SendMessageW(ai_btn, WM_SETFONT, font as WPARAM, 1);

            CTX = Some(Ctx {
                hwnd: h,
                edit,
                log,
                gutter,
                status,
                prog,
                ai_log,
                ai_in,
                ai_btn,
                band,
                tab_edit,
                tab_left,
                tab_msg,
                tree,
                lv_msg,
                split_left,
                split_bottom,
            });
            LOG_OLD_PROC = SetWindowLongPtrW(log, GWLP_WNDPROC, log_subclass as isize);
            LOG_SUBCLASSED = true;

            layout(h);
            DOCS.push(Doc { path: None, text: String::new(), enc: 0 });
            ACTIVE = 0;
            rebuild_tabs();
            update_title();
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
                    return 0;
                }
                if code == EN_VSCROLL {
                    sync_gutter();
                    return 0;
                }
                return 0;
            }
            match id {
                1 => new_doc(),
                5 => open_find(),
                60 => open_cfg(),
                n if n >= TAB_BTN_BASE && n < TAB_BTN_BASE + MAX_TABS => switch_to(n - TAB_BTN_BASE),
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
                70 => {
                    AI_SHOWN = !AI_SHOWN;
                    if let Some(c) = &CTX {
                        let sw = if AI_SHOWN { SW_SHOW } else { SW_HIDE };
                        ShowWindow(c.ai_log, sw);
                        ShowWindow(c.ai_in, sw);
                        ShowWindow(c.ai_btn, sw);
                    }
                    rebuild_tabs();
                    layout(h);
                    set_status(if AI_SHOWN { "AI 面板已开" } else { "AI 面板已关" });
                }
                401 => send_ai(),
                30 => {
                    MessageBoxW(
                        h,
                        wp(&w("Orwell Dev-C++ · Rust 重写 第 2 批\n错误行红底高亮 / 警告黄底 / 点日志跳转\nWin32 原生，Win7 SP1 兼容")),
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
        WM_APP_AI => {
            let items: Vec<(String, u32, bool)> = {
                let mut q = AI_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                let v = q.clone();
                q.clear();
                v
            };
            unsafe {
                if let Some(c) = &CTX {
                    SendMessageW(c.ai_log, WM_SETREDRAW, 0, 0);
                    for (t, col, nl) in items {
                        if nl {
                            append_log(c.ai_log, &t, col, RGB_WHITE);
                        } else {
                            append_raw(c.ai_log, &t, col);
                        }
                    }
                    SendMessageW(c.ai_log, WM_SETREDRAW, 1, 0);
                    InvalidateRect(c.ai_log, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_NOTIFY => {
            unsafe {
                if lparam == 0 {
                    return 0;
                }
                let hdr = &*(lparam as *const NMHDR444);
                if hdr.code as i32 == TCN_SELCHANGE {
                    if hdr.id == 200 {
                        let sel = SendMessageW(hdr.from as HWND, TCM_GETCURSEL, 0, 0) as usize;
                        if sel < DOCS.len() {
                            switch_to(sel);
                        }
                    } else if hdr.id == 202 {
                        let sel = SendMessageW(hdr.from as HWND, TCM_GETCURSEL, 0, 0) as i32;
                        if let Some(c) = &CTX {
                            let is_log = if sel == 2 { 5 } else { 0 };
                            ShowWindow(c.log, is_log);
                            ShowWindow(c.prog, is_log);
                        }
                    }
                }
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
    clear_highlights(c.edit);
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

// ---------------- 查找 / 替换 ----------------
const WS_POPUP: u32 = 0x8000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const SW_SHOWNA: i32 = 8;

static mut FIND_REG: bool = false;
static FIND_WPROC_READY: bool = true;

fn sel_range(c: HWND) -> (i32, i32) {
    unsafe {
        let mut cr = CHARRANGE { cp_min: -1, cp_max: -1 };
        SendMessageW(c, MSG_EXGETSEL, 0, &mut cr as *mut _ as LPARAM);
        (cr.cp_min.max(0), cr.cp_max.max(0))
    }
}

fn find_needle() -> String {
    unsafe {
        if FIND_IN == 0 {
            return String::new();
        }
        get_edit_text(FIND_IN).trim().to_string()
    }
}

fn find_repl() -> String {
    unsafe {
        if FIND_OUT == 0 {
            return String::new();
        }
        get_edit_text(FIND_OUT)
    }
}

/// 从当前光标往后找，找到就选中
fn find_next() {
    let needle = find_needle();
    if needle.is_empty() {
        return;
    }
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let text = get_edit_text(c.edit);
        let (a, b) = sel_range(c.edit);
        let from = if b > a { b } else { a };
        let hay: Vec<char> = text.chars().collect();
        let nee: Vec<char> = needle.chars().collect();
        let hl: Vec<char> = text.to_lowercase().chars().collect();
        let nl: Vec<char> = needle.to_lowercase().chars().collect();
        let start = from.max(0) as usize;
        let mut hit: Option<usize> = None;
        if nl.len() <= hay.len() {
            let mut i = start;
            while i + nl.len() <= hl.len() {
                if hl[i..i + nl.len()] == nl[..] {
                    hit = Some(i);
                    break;
                }
                i += 1;
            }
            // 找不到了就从文件头再来一遍
            if hit.is_none() && start > 0 {
                let mut i = 0usize;
                while i + nl.len() <= hl.len() && i < start {
                    if hl[i..i + nl.len()] == nl[..] {
                        hit = Some(i);
                        break;
                    }
                    i += 1;
                }
            }
        }
        match hit {
            Some(i) => {
                SendMessageW(
                    c.edit,
                    EM_EXSETSEL,
                    0,
                    &mut CHARRANGE { cp_min: i as i32, cp_max: (i + nee.len()) as i32 } as *mut _ as LPARAM,
                );
                SendMessageW(c.edit, EM_SCROLLCARET, 0, 0);
                SetFocus(c.edit);
                set_status(&format!("找到：第 {} 个字符", i + 1));
            }
            None => {
                log_now(&format!("[Find] 没有找到 \"{needle}\""));
                set_status("没找到");
            }
        }
    }
}

/// 当前选区若是要找的词，就地替换；否则先找下一个
fn replace_one() {
    let needle = find_needle();
    let repl = find_repl();
    if needle.is_empty() {
        return;
    }
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let (a, b) = sel_range(c.edit);
        let all: Vec<char> = get_edit_text(c.edit).chars().collect();
        let cur: String = if b > a && (b as usize) <= all.len() {
            all[a as usize..b as usize].iter().collect()
        } else {
            String::new()
        };
        if cur.to_lowercase() == needle.to_lowercase() {
            let ws = w(&repl);
            SendMessageW(c.edit, EM_REPLACESEL, 0, ws.as_ptr() as LPARAM);
            highlight_syntax();
        } else {
            find_next();
        }
    }
}

fn replace_all() {
    let needle = find_needle();
    let repl = find_repl();
    if needle.is_empty() {
        return;
    }
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let text = get_edit_text(c.edit);
        let hl: Vec<char> = text.to_lowercase().chars().collect();
        let nl: Vec<char> = needle.to_lowercase().chars().collect();
        let hay: Vec<char> = text.chars().collect();
        let rc: Vec<char> = repl.chars().collect();
        if nl.is_empty() || nl.len() > hay.len() {
            return;
        }
        let mut out: Vec<char> = Vec::with_capacity(hay.len());
        let mut i = 0usize;
        let mut n = 0usize;
        while i < hay.len() {
            if i + nl.len() <= hl.len() && hl[i..i + nl.len()] == nl[..] {
                out.extend_from_slice(&rc);
                i += nl.len();
                n += 1;
            } else {
                out.push(hay[i]);
                i += 1;
            }
        }
        let new_text: String = out.into_iter().collect();
        set_edit_text(c.edit, &new_text);
        highlight_syntax();
        GUTTER_LINES = -1;
        refresh_gutter();
        log_now(&format!("[Replace] 替换 {n} 处"));
        set_status(&format!("替换 {n} 处"));
    }
}

unsafe extern "system" fn find_proc(h: HWND, m: u32, wp_: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => {
            let hinst = GetModuleHandleW(std::ptr::null());
            let font = CreateFontW(-13, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wp(&w("Microsoft YaHei")));
            let l1 = CreateWindowExW(0, wp(&w("STATIC")), wp(&w("查找")), WS_CHILD | WS_VISIBLE, 10, 14, 48, 20, h, 0, hinst, std::ptr::null_mut());
            let l2 = CreateWindowExW(0, wp(&w("STATIC")), wp(&w("替换为")), WS_CHILD | WS_VISIBLE, 10, 46, 48, 20, h, 0, hinst, std::ptr::null_mut());
            FIND_IN = CreateWindowExW(0, wp(&w("EDIT")), std::ptr::null(), WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL, 62, 10, 300, 24, h, 301, hinst, std::ptr::null_mut());
            FIND_OUT = CreateWindowExW(0, wp(&w("EDIT")), std::ptr::null(), WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL, 62, 42, 300, 24, h, 302, hinst, std::ptr::null_mut());
            let b1 = CreateWindowExW(0, wp(&w("BUTTON")), wp(&w("查找下一个")), WS_CHILD | WS_VISIBLE, 10, 78, 100, 26, h, 311, hinst, std::ptr::null_mut());
            let b2 = CreateWindowExW(0, wp(&w("BUTTON")), wp(&w("替换")), WS_CHILD | WS_VISIBLE, 118, 78, 80, 26, h, 312, hinst, std::ptr::null_mut());
            let b3 = CreateWindowExW(0, wp(&w("BUTTON")), wp(&w("全部替换")), WS_CHILD | WS_VISIBLE, 206, 78, 100, 26, h, 313, hinst, std::ptr::null_mut());
            let b4 = CreateWindowExW(0, wp(&w("BUTTON")), wp(&w("关闭")), WS_CHILD | WS_VISIBLE, 314, 78, 60, 26, h, 314, hinst, std::ptr::null_mut());
            for w_ in [l1, l2, FIND_IN, FIND_OUT, b1, b2, b3, b4] {
                SendMessageW(w_, WM_SETFONT, font as WPARAM, 1);
            }
            0
        }
        WM_COMMAND => {
            match wp_ & 0xFFFF {
                n if n >= 500 && n < 500 + TB_ITEMS.len() => {
                    let id = TB_IDS[n - 500];
                    if id != 0 {
                        SendMessageW(h, WM_COMMAND, id, 0);
                    }
                }
                311 => find_next(),
                312 => replace_one(),
                313 => replace_all(),
                314 => {
                    FIND_HWND = 0;
                    FIND_IN = 0;
                    FIND_OUT = 0;
                    DestroyWindow(h);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            FIND_HWND = 0;
            0
        }
        _ => DefWindowProcW(h, m, wp_, lp),
    }
}

fn open_find() {
    unsafe {
        if FIND_HWND != 0 {
            ShowWindow(FIND_HWND, 5);
            SetFocus(FIND_IN);
            return;
        }
        if !FIND_REG {
            let class_name = w("OrwellFindWnd");
            let wc = WNDCLASSEXW {
                cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfn_wnd_proc: Some(find_proc),
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: GetModuleHandleW(std::ptr::null()),
                h_icon: 0,
                h_cursor: 0,
                hbr_background: COLOR_WINDOW as HBRUSH,
                lpsz_menu_name: std::ptr::null(),
                lpsz_class_name: class_name.as_ptr(),
                h_icon_sm: 0,
            };
            RegisterClassExW(&wc);
            FIND_REG = true;
        }
        let hwnd = CTX.as_ref().map(|c| c.hwnd).unwrap_or(0);
        let h = CreateWindowExW(
            0,
            wp(&w("OrwellFindWnd")),
            wp(&w("查找 / 替换")),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            200, 160, 460, 160, hwnd, 0, GetModuleHandleW(std::ptr::null()), std::ptr::null_mut(),
        );
        if h != 0 {
            FIND_HWND = h;
            ShowWindow(h, SW_SHOWNA);
            SetFocus(FIND_IN);
        }
    }
}

/// 打开 orwell.cfg 到编辑器（没有就生成默认的）
fn open_cfg() {
    unsafe {
        let p = cfg_path();
        if !std::path::Path::new(&p).exists() {
            let _ = std::fs::write(
                &p,
                "# Orwell Dev-C++ 编译选项（改完保存，下次生成 Makefile 时生效）\n# 已有 Makefile 的项目请直接改 Makefile\nCFLAGS=-std=gnu99 -O2 -Wall\nLDFLAGS=\n",
            );
        }
        match decode_file(&p) {
            Ok((text, enc)) => {
                stash_active();
                if DOCS.len() >= MAX_TABS {
                    log_now("[Tab] 标签太多，先存盘清空");
                    return;
                }
                DOCS.push(Doc { path: Some(p.clone()), text, enc });
                ACTIVE = DOCS.len() - 1;
                load_active();
                rebuild_tabs();
                log_now(&format!("[Cfg] {p}"));
            }
            Err(e) => log_now(&format!("[Cfg] 打开失败: {e}")),
        }
    }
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
            CW_USEDEFAULT, CW_USEDEFAULT, 999 + 16, 680 + 39, 0, menu, hinst, std::ptr::null_mut(),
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

// ================= AI 侧边栏 =================
// 传输走 WinINet（不是 WinHTTP）：Win7 的 WinHTTP 不支持 SNI，
// 访问 api.deepseek.com / api.openai.com 这种共享证书的站会直接握手失败；WinINet 支持。

#[link(name = "wininet")]
extern "system" {
    fn InternetOpenW(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> *mut std::ffi::c_void;
    fn InternetConnectW(h: *mut std::ffi::c_void, server: *const u16, port: u16, user: *const u16, pass: *const u16, svc: u32, flags: u32, ctx: usize) -> *mut std::ffi::c_void;
    fn HttpOpenRequestW(h: *mut std::ffi::c_void, verb: *const u16, path: *const u16, ver: *const u16, refs: *const u16, accept: *const *const u16, flags: u32, ctx: usize) -> *mut std::ffi::c_void;
    fn HttpSendRequestW(r: *mut std::ffi::c_void, hdrs: *const u16, hlen: i32, body: *mut std::ffi::c_void, blen: i32) -> i32;
    fn InternetReadFile(h: *mut std::ffi::c_void, buf: *mut std::ffi::c_void, len: u32, rd: *mut u32) -> i32;
    fn InternetCloseHandle(h: *mut std::ffi::c_void) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

/// JSON 字符串转义
fn json_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

/// 从 chat/completions 的返回里抠出 "content":"..."
fn json_extract_content(raw: &str) -> Option<String> {
    let key = "\"content\":\"";
    let start = raw.find(key)? + key.len();
    let rest = &raw[start..];
    let mut s = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(s),
            '\\' => match chars.next()? {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                '"' => s.push('"'),
                '\\' => s.push('\\'),
                '/' => s.push('/'),
                'u' => {
                    let h: String = chars.by_ref().take(4).collect();
                    if let Ok(v) = u32::from_str_radix(&h, 16) {
                        if let Some(ch) = char::from_u32(v) {
                            s.push(ch);
                        }
                    }
                }
                other => s.push(other),
            },
            _ => s.push(c),
        }
    }
    Some(s)
}

/// POST 一段 JSON；SSE 流式逐行回调 on_line（返回 false 即中止读取），返回整段原始文本
fn http_post_json(
    url: &str,
    headers: &str,
    body: &[u8],
    on_line: &mut dyn FnMut(&str) -> bool,
) -> Result<String, String> {
    let secure = url.starts_with("https://");
    let rest = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if host.is_empty() {
        return Err("AI_URL 格式不对（应在 orwell.cfg 里写 AI_URL=https://...）".to_string());
    }
    unsafe {
        let hs = w(host);
        let ps = w(path);
        let agent = w("RustDevCpp-AI/0.2");
        let sess = InternetOpenW(agent.as_ptr(), 1, std::ptr::null(), std::ptr::null(), 0);
        if sess.is_null() {
            return Err(format!("InternetOpen 失败 err={}", GetLastError()));
        }
        let port: u16 = if secure { 443 } else { 80 };
        let conn = InternetConnectW(
            sess,
            hs.as_ptr(),
            port,
            std::ptr::null(),
            std::ptr::null(),
            3,
            0,
            0,
        );
        if conn.is_null() {
            InternetCloseHandle(sess);
            return Err(format!("连接 {host} 失败 err={}", GetLastError()));
        }
        let mut flags: u32 = 0x0400_0000 | 0x8000_0000; // NO_CACHE_WRITE | RELOAD
        if secure {
            flags |= 0x0080_0000; // SECURE
        }
        let req = HttpOpenRequestW(
            conn,
            wp(&w("POST")),
            ps.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
            0,
        );
        if req.is_null() {
            InternetCloseHandle(conn);
            InternetCloseHandle(sess);
            return Err(format!("建请求失败 err={}", GetLastError()));
        }
        let bs = w(headers);
        let mut b = body.to_vec();
        let ok = HttpSendRequestW(
            req,
            bs.as_ptr(),
            bs.len() as i32 - 1,
            b.as_mut_ptr() as *mut std::ffi::c_void,
            b.len() as i32,
        );
        let mut out: Vec<u8> = Vec::new();
        let mut raw = String::new();
        let mut pending: Vec<u8> = Vec::new();
        let mut keep_going = true;
        if ok != 0 {
            loop {
                let mut rd: u32 = 0;
                let mut buf = [0u8; 8192];
                let r = InternetReadFile(
                    req,
                    buf.as_mut_ptr() as *mut std::ffi::c_void,
                    buf.len() as u32,
                    &mut rd,
                );
                if r == 0 || rd == 0 {
                    break;
                }
                let got = &buf[..rd as usize];
                out.extend_from_slice(got);
                if raw.len() < 1024 * 1024 {
                    raw.push_str(&String::from_utf8_lossy(got));
                }
                pending.extend_from_slice(got);
                // 只解码完整的行，避免把一个 UTF-8 字符切两半
                if let Some(pos) = pending.iter().rposition(|&b| b == b'\n') {
                    let complete: Vec<u8> = pending[..=pos].to_vec();
                    pending.drain(..=pos);
                    let s = String::from_utf8_lossy(&complete).to_string();
                    for line in s.lines() {
                        if !on_line(line) {
                            keep_going = false;
                            break;
                        }
                    }
                }
                if !keep_going || out.len() > 4 * 1024 * 1024 {
                    break;
                }
            }
        }
        if keep_going && !pending.is_empty() {
            let s = String::from_utf8_lossy(&pending).to_string();
            for line in s.lines() {
                let _ = on_line(line);
            }
        }
        InternetCloseHandle(req);
        InternetCloseHandle(conn);
        InternetCloseHandle(sess);
        if ok == 0 {
            return Err(format!("发送失败 err={}（Win7 请确认已装 TLS1.2 更新 KB3140245）", GetLastError()));
        }
        let text = if raw.trim().is_empty() {
            String::from_utf8_lossy(&out).to_string()
        } else {
            raw
        };
        if text.trim().is_empty() {
            return Err("服务器返回空（检查 AI_KEY / AI_URL）".to_string());
        }
        Ok(text)
    }
}

unsafe fn ai_line(text: &str, color: u32) {
    if let Some(c) = &CTX {
        append_log(c.ai_log, text, color, RGB_WHITE);
    }
}

fn ai_push(text: String, color: u32) {
    let mut q = AI_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    q.push((text, color, true));
}

/// 流式增量：不换行，直接续在同一行
fn ai_push_raw(text: String, color: u32) {
    if text.is_empty() {
        return;
    }
    let mut q = AI_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    q.push((text, color, false));
}

/// 关一行（流式结束后用）
fn ai_push_eol() {
    let mut q = AI_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    q.push((String::new(), RGB_WHITE, true));
}

/// 从一条 SSE 里的 "content":"..." 抠增量文本
fn sse_delta(line: &str) -> Option<String> {
    let t = line.trim();
    if !t.starts_with("data:") {
        return None;
    }
    let payload = t.trim_start_matches("data:").trim();
    if payload == "[DONE]" {
        return None;
    }
    let key = "\"content\":\"";
    let start = payload.find(key)? + key.len();
    let rest = &payload[start..];
    let mut s = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(s),
            '\\' => match chars.next()? {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                '"' => s.push('"'),
                '\\' => s.push('\\'),
                '/' => s.push('/'),
                'u' => {
                    let h: String = chars.by_ref().take(4).collect();
                    if let Ok(v) = u32::from_str_radix(&h, 16) {
                        if let Some(ch) = char::from_u32(v) {
                            s.push(ch);
                        }
                    }
                }
                other => s.push(other),
            },
            _ => s.push(c),
        }
    }
    Some(s)
}

/// 点“发送”：把输入框内容丢给模型
fn send_ai() {
    unsafe {
        let c = match &CTX {
            Some(c) => c,
            None => return,
        };
        let q = get_edit_text(c.ai_in).trim().to_string();
        if q.is_empty() {
            return;
        }
        ai_line(&format!("你: {q}"), 0x0080_0000);
        SetWindowTextW(c.ai_in, wp(&w("")));
        ai_line("AI:", 0x0080_8080);
        let hwnd = c.hwnd;
        std::thread::spawn(move || {
            let key = read_cfg("AI_KEY", "");
            if key.is_empty() {
                ai_push(
                    "没配 AI_KEY。在 orwell.cfg 里加：\nAI_KEY=sk-xxx\nAI_URL=https://api.deepseek.com/chat/completions\nAI_MODEL=deepseek-chat".to_string(),
                    RGB_RED,
                );
                PostMessageW(hwnd, WM_APP_AI, 0, 0);
                return;
            }
            let url = read_cfg("AI_URL", "https://api.deepseek.com/chat/completions");
            let model = read_cfg("AI_MODEL", "deepseek-chat");
            let stream_on = read_cfg("AI_STREAM", "1");
            let stream_on = !(stream_on == "0" || stream_on.eq_ignore_ascii_case("false"));
            let body = format!(
                "{{\"model\":\"{}\",\"stream\":{},\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
                json_escape(&model),
                if stream_on { "true" } else { "false" },
                json_escape(&q)
            );
            let headers = format!(
                "Content-Type: application/json\r\nAuthorization: Bearer {}\r\nAccept: text/event-stream\r\n",
                key
            );
            if stream_on {
                let mut got = false;
                let mut buf = String::new();
                let mut last_push = std::time::Instant::now();
                let res = http_post_json(&url, &headers, body.as_bytes(), &mut |line| {
                    if let Some(d) = sse_delta(line) {
                        if !d.is_empty() {
                            got = true;
                            buf.push_str(&d);
                            // 攒到 80 字或 50ms 再刷一次，Win7 上别把 UI 打死
                            if buf.len() >= 80 || last_push.elapsed().as_millis() >= 50 {
                                ai_push_raw(buf.clone(), 0x0000_0000);
                                PostMessageW(hwnd, WM_APP_AI, 0, 0);
                                buf.clear();
                                last_push = std::time::Instant::now();
                            }
                        }
                    }
                    true
                });
                if !buf.is_empty() {
                    ai_push_raw(buf, 0x0000_0000);
                }
                match res {
                    Ok(rawtext) => {
                        if got {
                            ai_push_eol();
                        } else {
                            let head: String = rawtext.chars().take(400).collect();
                            ai_push(
                                format!("AI: 没收到流式增量，原文前 400 字:\n{head}"),
                                0x0000_0000,
                            );
                        }
                    }
                    Err(e) => {
                        ai_push(format!("AI: {e}"), RGB_RED);
                    }
                }
            } else {
                let res = http_post_json(&url, &headers, body.as_bytes(), &mut |_| true);
                match res {
                    Ok(raw) => match json_extract_content(&raw) {
                        Some(t) => ai_push(format!("AI:\n{t}"), 0x0000_0000),
                        None => {
                            let head: String = raw.chars().take(400).collect();
                            ai_push(format!("AI: 解析失败，原文前 400 字:\n{head}"), RGB_ORANGE);
                        }
                    },
                    Err(e) => ai_push(format!("AI: {e}"), RGB_RED),
                }
            }
            PostMessageW(hwnd, WM_APP_AI, 0, 0);
        });
    }
}
