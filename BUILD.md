# 构建

仓库根目录有 `rust-toolchain.toml`，锁死 **Rust 1.77.0** + `x86_64-pc-windows-gnu` 目标，
在仓库里直接 `cargo build` 就会用 1.77.0（rustup 会自动装）。

为什么非锁不可：Rust 1.78 起官方把 Windows 目标的最低系统要求提到 Win10，新版 std 会静态导入
`api-ms-win-core-synch-l1-2-0.dll` 里的 `WaitOnAddress` / `WakeByAddressAll` / `WakeByAddressSingle`。
Win7 没这组 API，加载器解析不了，exe 一启动就是 `0xC0000005`（不是弹“缺少入口点”）。

## Linux 交叉编译（推荐，已在 Ubuntu 22.04 实测）

```bash
sudo apt install gcc-mingw-w64-x86-64
rustup toolchain install 1.77.0 --profile minimal --target x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

产物：`target/x86_64-pc-windows-gnu/release/orwell.exe`

编完对一下导入表，不许出现 `api-ms-win-*` / `WaitOnAddress` / `WakeByAddress`：

```bash
x86_64-w64-mingw32-objdump -p target/x86_64-pc-windows-gnu/release/orwell.exe | grep -E "DLL Name|WaitOnAddress|WakeByAddress"
```

合法结果只有这 10 个 DLL：ADVAPI32、bcrypt、COMCTL32、comdlg32、GDI32、KERNEL32、msvcrt、ntdll、USER32、WININET。

## Windows 7 本机

```
rustup toolchain install 1.77.0
rustup target add --toolchain 1.77.0 x86_64-pc-windows-gnu
cargo +1.77.0 build --release
```

## 运行

把 `gcc.exe`（任意 mingw-w64）放进 PATH，或放到 `orwell.exe` 同目录。菜单 执行 → 编译并运行。