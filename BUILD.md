# 构建

## Linux 交叉编译（推荐，已在 Ubuntu 22.04 实测）

```bash
sudo apt install gcc-mingw-w64-x86-64
rustup toolchain install 1.77.0
rustup target add x86_64-pc-windows-gnu

CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --target x86_64-pc-windows-gnu --release
```

产物：`target/x86_64-pc-windows-gnu/release/orwell.exe`

## Windows 7 本机

```
rustup toolchain install 1.77.0
rustup target add x86_64-pc-windows-gnu
cargo build --release
```

注意：Rust 1.78 起官方不再支持 Windows 7 作为目标平台，必须锁 1.77 或更早。

## 运行

把 `gcc.exe`（任意 mingw-w64）放进 PATH，或放到 `orwell.exe` 同目录。菜单 执行 → 编译并运行。
