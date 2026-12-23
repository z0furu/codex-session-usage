#!/bin/bash
# Build the local Apple Silicon fork with upstream's pinned prebuilt V8.
set -euo pipefail
cd "$(dirname "$0")"
export GITHUB_WORKSPACE="$PWD"
export RUNNER_TEMP="$HOME/Library/Caches/codex-usage-v8"
export RUSTUP_TOOLCHAIN=1.99.1
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/protobuf@21/bin:$PATH"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
export RUSTY_V8_ARCHIVE="$RUNNER_TEMP/librusty_v8_ptrcomp_sandbox_release_aarch64-apple-darwin.a.gz"
export RUSTY_V8_SRC_BINDING_PATH="$RUNNER_TEMP/src_binding_ptrcomp_sandbox_release_aarch64-apple-darwin.rs"
mkdir -p "$RUNNER_TEMP"
for file in "$RUSTY_V8_ARCHIVE" "$RUSTY_V8_SRC_BINDING_PATH"; do
    if [[ ! -f "$file" ]]; then
        curl -fsSL --retry 2 -o "$file.part" "https://github.com/openai/codex/releases/download/rusty-v8-v152.2.0/${file##*/}"
        mv "$file.part" "$file"
    fi
done
grep 'aarch64-apple-darwin' third_party/v8/rusty_v8_152_2_0.sha256 |
    (cd "$RUNNER_TEMP" && shasum -a 256 -c -)
if [[ ! -s "$RUNNER_TEMP/v8-metadata.toml" ]]; then
    python3 -B .github/scripts/prebuilt_v8_source.py --metadata-only
fi
cd codex-rs
lld="$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin/gcc-ld/ld64.lld"
cargo --config "$RUNNER_TEMP/v8-metadata.toml" rustc --locked -p codex-cli --bin codex -- -C "link-arg=-fuse-ld=$lld" -C link-arg=-Wl,-x
strip -u -o target/codex-native-arm64 target/debug/codex
codesign --force --sign - target/codex-native-arm64
codesign --verify target/codex-native-arm64
target/codex-native-arm64 --version
