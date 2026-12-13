**⚠️ 实验版，没在真机 Win7 跑过。有 bug、有崩溃、编译失败、界面错位——开 Issue：https://github.com/xiaowu152/rust-dev-cpp/issues/new；想改代码、加功能、修 bug——直接提 PR：https://github.com/xiaowu152/rust-dev-cpp/pulls 。你就是测试者，也是贡献者，报上来或提交上来我都看。**

# Rust Dev-C++（Orwell Dev-C++ 的 Rust 全量重写）

目标平台：**Win7 SP1 x64 / Win10 / Win11**。纯 Win32 API 手写 FFI，零外部 crate，不拉任何 GUI 框架。

当前版本：**Beta 0.2 build 2（C++ 实验版）**

## 下载

不要去 Release 页翻，直接点：

- **安装包**（自带 MinGW-w64 gcc + g++ + mingw32-make）
  https://github.com/xiaowu152/rust-dev-cpp/releases/download/v0.1.0-beta.2/orwell-setup-0.1.0-beta.2.exe
  - **66,450,074 字节（63.4 MiB）**，MD5 `759f9d78ac25d4afd92b631f3c4ba790`
- **单文件主程序**（不带工具链，需要你本机有 gcc/g++）
  https://github.com/xiaowu152/rust-dev-cpp/releases/download/v0.1.0-beta.2/orwell.exe
  - **411,136 字节**，MD5 `d6c9fd17f8263158529701d8274c9c21`

装完桌面就有快捷方式，不用自己配 PATH（安装器会把 `toolchain\bin` 追加进系统环境变量）。

## 功能

- **标签页**：多文档切换，最多 9 页
- **查找 / 替换**：独立弹窗，支持“全部替换”
- **编译一律走 Makefile**：目录里没 Makefile 就自动生成；工程目录里 `.c` / `.cpp` / `.cc` / `.cxx` 自动收进 `SRCS`
- **C++ 支持（本版新增，实验）**：工程里有 `.cpp` 时自动生成的 Makefile 改走 `g++`，`CXXFLAGS` 默认 `-std=gnu++17 -O2`，链接自动加 `-lstdc++`；纯 C 工程仍走 `gcc`
- **orwell.cfg**：键值形式改 `CFLAGS` / `CXXFLAGS` / `LDFLAGS`
- **编码**：读盘自动识别 BOM / UTF-8，否则按 GBK(CP936)；保存按原编码写回
- **行号栏**跟随编辑区滚动同步
- **语法高亮**：关键字蓝、字符串暗红、注释绿、数字紫；只改字色，不冲掉错误背景
- **错误标记**：错误行淡红底、警告黄底；日志红字/橙字；点日志任意一行跳源码并高亮
- 日志区批量冻结再刷，不会像原版 Dev-C++ 那样整框重画、进度条抽搽

## 怎么提 PR

1. Fork 仓库，从 `main` 开个分支，名字随便（`fix-xxx` / `feat-xxx`）
2. 改 `src/main.rs`（主逻辑）或 `src/win.rs`（Win32 FFI），别动 `tools/` 下的历史补丁
3. 本地先过一遍：
   ```
   rustup target add x86_64-pc-windows-gnu
   cargo check --target x86_64-pc-windows-gnu
   ```
4. 提 PR，说清楚改了什么、在什么环境下试过（有 Win7 截图最好，没有也写清楚）

## 已知限制（请先看再报 bug）

- 从未在真机 Win7 上跑过，只在 Linux 端 `cargo check` + CI 交叉编译验证
- C++ 代码路径只验证过“配方能出 PE”，没验证 Win7 下 `toolchain\bin\g++.exe` 实际行为
- 工具链里没有 gfortran、gdb、cmake、C++ 以外的其他语言前端

## 自己编

```
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

产物 `target/x86_64-pc-windows-gnu/release/orwell.exe`。

## 源码说明

`src/main.rs` 是全部逻辑（约 1650 行），`src/win.rs` 是 Win32 FFI 声明。历史补丁在 `tools/` 下。

许可证：GPL-2.0（与 Orwell Dev-C++ 一致）。
