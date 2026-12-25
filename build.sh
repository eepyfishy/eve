#!/bin/sh
# Build and test eve on this PC. TOOLS is an llvm-mingw folder; the output
# goes to OUT, never into the source.
set -e
cd "$(dirname "$0")"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$TOOLS/bin/x86_64-w64-mingw32-clang.exe"
export RUSTFLAGS="-C target-feature=+crt-static" CARGO_TARGET_DIR="$OUT"
export PATH="$TOOLS/bin:$PATH"
"$HOME/.cargo/bin/cargo" "$@"
