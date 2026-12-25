#!/usr/bin/env bash
set -euo pipefail

# Build macOS .dmg locally on a Mac (Apple Silicon, Intel, or Universal).
# Usage:
#   ./scripts/build-macos.sh            # native architecture
#   ./scripts/build-macos.sh --universal # Apple Silicon + Intel universal DMG

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

if ! command -v cargo >/dev/null 2>&1; then
  echo "未检测到 Rust/Cargo，请先安装：curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  exit 1
fi

if ! command -v npx >/dev/null 2>&1; then
  echo "未检测到 Node.js / npx，请先安装 Node.js 20+（如 brew install node）。"
  exit 1
fi

if [[ "${1:-}" == "--universal" ]]; then
  echo ">>> 安装双架构 Rust 目标 (aarch64 + x86_64)..."
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  echo ">>> 开始构建 macOS 通用版 (Universal) DMG..."
  npx --yes @tauri-apps/cli@2 build --target universal-apple-darwin --bundles dmg
  BUNDLE_DIR="src-tauri/target/universal-apple-darwin/release/bundle/dmg"
  OUT_NAME="合肥工业大学AI4S使用助手-macOS-Universal.dmg"
else
  ARCH="$(uname -m)"
  echo ">>> 开始构建 macOS (${ARCH}) DMG..."
  npx --yes @tauri-apps/cli@2 build --bundles dmg
  BUNDLE_DIR="src-tauri/target/release/bundle/dmg"
  if [[ "$ARCH" == "arm64" ]]; then
    OUT_NAME="合肥工业大学AI4S使用助手-macOS-AppleSilicon.dmg"
  else
    OUT_NAME="合肥工业大学AI4S使用助手-macOS-Intel.dmg"
  fi
fi

DMG_SRC="$(find "$BUNDLE_DIR" -maxdepth 1 -name '*.dmg' | head -n 1)"
if [[ -z "$DMG_SRC" ]]; then
  echo "构建完成但未找到 DMG 文件，请检查 $BUNDLE_DIR"
  exit 1
fi

cp -f "$DMG_SRC" "$ROOT_DIR/$OUT_NAME"
echo ">>> 构建成功：$ROOT_DIR/$OUT_NAME"
