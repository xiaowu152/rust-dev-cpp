      - name: 装 Rust + 交叉编译 orwell.exe
        if: steps.gate.outputs.skip == '0'
        run: |
          sudo apt-get install -y gcc-mingw-w64-x86-64
          rustup target add x86_64-pc-windows-gnu || true
          cargo build --release --target x86_64-pc-windows-gnu
          mkdir -p dist
          cp target/x86_64-pc-windows-gnu/release/orwell.exe dist/orwell.exe
          ls -l dist/orwell.exe
          md5sum dist/orwell.exe | tee dist/orwell.exe.md5
