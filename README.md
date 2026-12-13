# rust-dev-cpp

Orwell Dev-C++ 的 Rust 全量重写。alpha 0.1，Win32 原生，Windows 7 SP1 可运行。

## 下载（就在本仓库里，不靠 Release）

可执行文件已直接放进仓库的 `dist/` 目录。点下面的链接就能下，不需要去 Release 页，也没有 Release 页：

- **直接下载 exe**：https://github.com/xiaowu152/rust-dev-cpp/raw/main/dist/orwell.exe
- 浏览文件页（能看到大小和提交记录）：https://github.com/xiaowu152/rust-dev-cpp/blob/main/dist/orwell.exe
- **校验用 MD5**：https://github.com/xiaowu152/rust-dev-cpp/raw/main/dist/orwell.exe.md5

下完先对一下：`361,984` 字节，MD5 `d3c799992ec2cc4cebf697683536f4a7`。对不上就是下载残了，重下。

## 这不是 Mini IDE

目标是把 Dev-C++ 5.11 的 59 个 Pascal 单元 / 37 个窗体逐模块重写成 Rust，一个功能都不少。当前是 alpha 0.1，只完成了前两批。

## 已完成（alpha 0.1）

**第 1 批 · 应用壳 / 编辑器 / 编译流水线**

- 主窗口、菜单（文件 / 执行 / 帮助）、原生打开与保存对话框
- 编辑区用 RICHEDIT20W，输入法、滚动、剪贴板交给系统
- gcc 调用、stdout/stderr 异步捕获、进度条跑马灯、一键运行
- 编译日志走 `WM_SETREDRAW` 批量冻结再一次性刷，从设计上避开原版 TMemo 逐行 append 的重绘风暴

**第 2 批 · 错误高亮**

- 诊断解析：`file:line:col: error|warning:`，Windows 盘符 `C:\` 也能正确切分
- 错误行淡红底 `RGB(255,200,200)`，警告行淡黄底 `RGB(255,255,200)`
- 日志里 error 行红字、warning 行橙字
- 编译失败自动跳到第一个 error；点日志任意诊断行跳到对应源码行并高亮
- 用 `CHARFORMAT2W` + `CFM_BACKCOLOR`（x64 上 116 字节，与 Windows SDK 一致）

## 未完成（后续批次）

CppParser 语法分析与补全、SynEdit 高亮层、Project 工程模型、Debugger 的 GDB 集成、30+ 配置对话框、devCFG、多语言、AStyle/ClangFormat、包管理器、打印、宏与 DDE。

## 编译

Linux 交叉编译：

```
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
cargo build --target x86_64-pc-windows-gnu --release
```

Win7 本机：锁 Rust 1.77（1.78 起官方不再支持 Win7 目标），target 用 `x86_64-pc-windows-gnu`。
仓库自带的 `build-exe` 工作流就是这个流程：ubuntu-22.04 + gcc-mingw-w64 + Rust 1.77，产物直接提交到 `dist/`。

## 产物

- `dist/orwell.exe` 361,984 字节 / MD5 `d3c799992ec2cc4cebf697683536f4a7`（Actions 构建，与本地构建字节数一致，哈希不同属于正常）
- 依赖 DLL：ADVAPI32 / bcrypt / comdlg32 / GDI32 / KERNEL32 / msvcrt / ntdll / USER32，全部 Win7 自带（CI 已把 UCRT / api-ms-win 导入当作硬性失败）

## 结构

- `src/win.rs` — 全部 Win32 FFI 与常量
- `src/main.rs` — 业务逻辑
- `dist/` — 可执行文件（由 `build-exe` 工作流一次写入）

## 状态

alpha 0.1，未经真实 Windows 实机验证渲染效果（构建机无 wine），仅验证编译、结构体尺寸、导入表。
