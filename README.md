# Rust Dev-C++（Orwell Dev-C++ 的 Rust 全量重写）

目标平台：**Win7 SP1 x64 / Win10 / Win11**（纯 Win32 API 手写 FFI，零外部 crate，不依赖任何 GUI 框架）。

## 下载（当前正式版 1.0.0 alpha）

**直接从这里下，不用去 Release 页找：**

- 安装包（自带 MinGW-w64 GCC + mingw32-make）：
  https://github.com/xiaowu152/rust-dev-cpp/releases/download/v1.0.0-alpha/orwell-setup-1.0.0-alpha.exe
  - 大小 **61,964,672 字节（59.1 MiB）**
  - MD5 `973212ed47c79194145e4cd187a9567a`
- 单文件主程序（工具链需自行准备）：
  https://github.com/xiaowu152/rust-dev-cpp/releases/download/v1.0.0-alpha/orwell.exe
  - 大小 **409,600 字节**
  - MD5 `8128eadaf8c551fdda8827cede8c90aa`

装完桌面就有快捷方式，不需要再配任何环境变量（安装器会把 `toolchain\bin` 追加进系统 PATH）。

## 1.0.0 alpha 功能

- **标签页**：多文档切换，最多 9 页
- **查找 / 替换**：独立弹窗，支持“全部替换”
- **编译一律走 Makefile**：目录里没 Makefile 就自动生成，工程目录里的 `.c` 自动收进 `SRCS`
- **orwell.cfg**：键值形式调 `CFLAGS` / `LDFLAGS`
- **编码**：读盘自动识别 BOM / UTF-8，否则按 GBK(CP936)；保存按原编码写回
- **行号栏**跟随编辑区滚动同步
- **C 语法高亮**：关键字蓝、字符串暗红、注释绿、数字紫；只改字色，不冲掉错误背景
- **错误标记**：编译错误行淡红底、警告黄底；日志里红字/橙字；点日志任意一行跳源码并高亮
- 日志区批量冻结后再刷，不会像原版 Dev-C++ 那样整框重画、进度条抽搽

## 自己编

```
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

产物 `target/x86_64-pc-windows-gnu/release/orwell.exe`。

## 源码说明

`src/main.rs` 是全部逻辑（约 1600 行），`src/win.rs` 是 Win32 FFI 声明。
如果看到 `src/main.rs` 行数明显偏少，说明仓库还没同步完，可看 `tools/patch-1.0.patch.gz.b64`（CI 用它把 alpha.7 基线打成 1.0）。

许可证：GPL-2.0（与 Orwell Dev-C++ 一致）。
