#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target/linux}"
cargo build --release --locked -p learn_wgpu
destination="dist/linux-x86_64"
mkdir -p "$destination"
cp "$CARGO_TARGET_DIR/release/learn_wgpu" "$destination/learn_wgpu"
cp -R assets "$destination/"
cp PACKAGING.md "$destination/"
chmod +x "$destination/learn_wgpu"
tar -czf dist/linux-x86_64.tar.gz -C dist linux-x86_64
printf 'Package Linux : %s\n' "$destination"
