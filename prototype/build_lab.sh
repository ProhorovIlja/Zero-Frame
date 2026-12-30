#!/usr/bin/env bash
# Manual local Linux build and smoke test. No background processes.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
case "$(uname -s):$(uname -m)" in
  Linux:x86_64) ;;
  *) echo "Use README.md for other platforms." >&2; exit 2 ;;
esac
cargo test --locked --manifest-path Cargo.toml
cargo build --locked --release --manifest-path bridge/Cargo.toml "$@"
mkdir -p client/bin
cp bridge/target/release/libzero_frame_bridge.so client/bin/
"${GODOT:-godot}" --headless --path client --import
"${GODOT:-godot}" --headless --path client --script res://smoke.gd
"${GODOT:-godot}" --headless --path client --script res://practice_smoke.gd
