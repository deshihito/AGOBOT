#!/bin/sh
# AGOBOT Web クライアント（WASM）のビルド。
# 成果物は public/assets/client/ へ出力し、サーバーが静的配信する。
# 使い方: web/ で ./build-client.sh
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

WBG_VERSION="0.2.100"
WBG_DIR="tools/wasm-bindgen-$WBG_VERSION"
WBG="$WBG_DIR/wasm-bindgen"

if ! rustup target list --installed | grep -qx "wasm32-unknown-unknown"; then
  rustup target add wasm32-unknown-unknown
fi

# wasm-bindgen CLI は Cargo.toml の依存とバージョンを一致させる。
if [ ! -x "$WBG" ]; then
  mkdir -p "$WBG_DIR"
  archive="wasm-bindgen-$WBG_VERSION-x86_64-unknown-linux-musl.tar.gz"
  curl -fsSL -o "/tmp/$archive" \
    "https://github.com/rustwasm/wasm-bindgen/releases/download/$WBG_VERSION/$archive"
  tar -xzf "/tmp/$archive" -C "$WBG_DIR" --strip-components=1
fi

(cd client && cargo build --release --target wasm32-unknown-unknown)

mkdir -p public/assets/client
"$WBG" client/target/wasm32-unknown-unknown/release/agobot_web_client.wasm \
  --target web \
  --out-dir public/assets/client \
  --out-name agobot-web-client

echo "client built: public/assets/client/agobot-web-client.js"
