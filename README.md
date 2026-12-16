**⚠️ 实验版，没在真机 Win7 跑过。有 bug、有崩溃、编译失败、界面错位——开 Issue：https://github.com/xiaowu152/rust-dev-cpp/issues/new；想改代码、加功能、修 bug——直接提 PR：https://github.com/xiaowu152/rust-dev-cpp/pulls 。你就是测试者，也是贡献者。**

# Rust Dev-C++

[![release](https://img.shields.io/github/v/release/xiaowu152/rust-dev-cpp?include_prereleases&label=build&color=000000)](https://github.com/xiaowu152/rust-dev-cpp/releases)
[![platform](https://img.shields.io/badge/platform-Windows%207%20%7C%2010%20%7C%2011-000000)](https://github.com/xiaowu152/rust-dev-cpp)
[![binary](https://img.shields.io/badge/binary-459%20KB-000000)](https://github.com/xiaowu152/rust-dev-cpp/releases)
[![built with](https://img.shields.io/badge/Rust-Win32%20FFI-000000)](https://github.com/xiaowu152/rust-dev-cpp)
[![license](https://img.shields.io/badge/license-GPL--2.0-000000)](https://github.com/xiaowu152/rust-dev-cpp)
[![issues](https://img.shields.io/github/issues/xiaowu152/rust-dev-cpp?color=000000)](https://github.com/xiaowu152/rust-dev-cpp/issues)

**一个 459 KB 的 Dev-C++。** Orwell Dev-C++ 5.11 的 Rust 重写：外壳、菜单、快捷键全部照原版 `main.dfm` 摆，窗口全走 Win32 API——不依赖 Qt / Electron / .NET，Win7 SP1 双击就开。

目标平台：**Win7 SP1 x64 / Win10 / Win11**。纯 Win32 手写 FFI，零外部 crate。

当前版本：**0.1 build 10**（对外版本 0.1 固定，内部 build 每次递增）。

## build 10 修了什么

Win7 上双击就报 `0xC0000005` 的根因有两个，都修了：

1. **CI 没锁 Rust 版本。** Rust 1.78 起官方把 Windows 目标的最低系统要求提到 Win10，新版 std 静态导入 `api-ms-win-core-synch-l1-2-0.dll`（`WaitOnAddress` / `WakeByAddress*`），Win7 没这组 API，加载器解析不了，进程一启动就 0xC0000005。现在 `rust-toolchain.toml` 和 CI 都锁死 Rust 1.77.0，CI 里还加了导入表自检，出现 `api-ms-win-*` 直接不发布。
2. **build 8 把 `TCITEMW` 改坏了。** `dwState` / `dwStateMask` 在 Windows SDK 里是 `DWORD` 不是 `LPARAM`，`pszText` 在偏移 16、结构体 40 字节；改错后控件从偏移 16 读到 0 当文本指针，真 Windows 上一样 0xC0000005。现已照 SDK 字段恢复，并加了编译期 `size_of` / `offset_of` 断言。

另外清掉了 build 9 的诊断日志代码和仓库里的旧产出残留，`tools/` 里只剩一份 build10 补丁；改成 GUI 子系统（不弹控制台黑窗）。

## 为什么重写原版

原版 5.11 是 Delphi 7 的产物，它的编译日志区把 `TMemo` 逐行追加再整框重画，老机器上滚得发疯、进度条走到一半就抽一下；这属于消息循环的写法，与显卡无关。这版把日志攒成批、关掉重画再一次性刷新，顺手把诊断解析、行号栏、语法高亮都重做。

## 下载

别去 Release 页翻，直接看 [Releases](https://github.com/xiaowu152/rust-dev-cpp/releases)：

- **安装包** `orwell-setup-0.1.exe`（约 66 MB，自带 MinGW-w64 `gcc` / `g++` / `mingw32-make`）
- **单文件** `orwell.exe`（459 KB，用你自己的 MinGW / TDM-GCC）
- 每个 release 都带 `orwell-setup.md5`（MD5 + 字节数）和 `orwell-src-buildN.zip`（当轮完整源码）

Win7 跑 AI 侧边栏需要 TLS 1.2（KB3140245 或 IE11）。

## 功能

- **5.11 的界面**：客户区 999x680、MS Sans Serif -11、顶部 56px 工具条带（8 组 33 个按钮 + 3 个下拉）、左侧 193px 三页、中间页签、底部 183px 六页、状态栏 4 段、165 条菜单带原版快捷键
- **编译一律走 Makefile**：没 Makefile 就自动生成；含 `.cpp` 时切 `g++ -std=gnu++17`，纯 C 走 `gcc -std=gnu99`；两个都能自己改
- **报错看得见**：自写诊断解析 `file:line:col: error|warning:`（能正确处理 `C:\` 盘符冒号），错误行日志红字、源码行淡红底、警告黄底，点日志跳源码，失败自动跳第一个 error
- **日志不再抖**：编译输出进队列，攒批冻结重画再刷，老机器不会满屏滚
- **编码**：打开先试 UTF-8，否则 GBK(CP936)；保存按原编码写回，不偷改文件
- **行号 + 高亮**：独立行号栏跟随滚动；关键字 / 字符串 / 注释 / 数字四色，只改字色不动背景
- **AI 侧边栏**（额外加的，不是原版）：右侧面板，`Ctrl+I` 开关，OpenAI 兼容接口，默认 DeepSeek，流式输出，可关

AI 面板配置写在 exe 同目录 `orwell.cfg`：

```
AI_KEY=sk-xxx
AI_URL=https://api.deepseek.com/chat/completions
AI_MODEL=deepseek-chat
AI_STREAM=1
```

## 已知问题（说在明处）

- 工具条按钮现在是两字母占位，原版 16x16 图标条还没从资源里提出来
- 左侧 Classes / Debug 两页、ClassBrowser、Debugging 页按钮组还是空的
- Compiler 页列表未接诊断数据，报错目前只在 Compile log 页里显示
- 左右、上下两个分割条只是画线，不能拖
- build 10 仍没在真机 Win7 SP1 上复测过（导入表已核对只剩 Win7 自带 DLL，Wine 下能开）；AI 流式也还没跑过一次真实的 SSE 会话

## 怎么提 PR

1. Fork 仓库，从 `main` 开分支（`fix-xxx` / `feat-xxx`）
2. 改 `src/main.rs`（主逻辑）或 `src/win.rs`（Win32 FFI）
3. 本地先跑 `cargo check --target x86_64-pc-windows-gnu`（`rust-toolchain.toml` 会把工具链锁在 1.77.0，别升）
4. 开 PR，写清改什么、为什么、有没有在真机上验证

## 构建

```
rustup toolchain install 1.77.0 --profile minimal --target x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

必须锁 **Rust 1.77.0**（`rust-toolchain.toml` 已写死），原因见上。交叉编译器要 x86_64-w64-mingw32-gcc。安装包用 NSIS：`makensis -DAPPVER=0.1 -DBUILD_NO=10 installer/orwell.nsi`。

## 许可

GPL-2.0，和原版 Dev-C++ 一致。
