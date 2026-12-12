#!/usr/bin/env sh
set -eu

if ! command -v cargo >/dev/null 2>&1; then
    if [ -f "$HOME/.cargo/env" ]; then
        . "$HOME/.cargo/env"
    fi
fi

cargo build --release -p osu-graphics

mkdir -p osu.Desktop/bin/Release/net10.0
mkdir -p osu.Android/libs/arm64-v8a

if [ -f target/release/libosu_graphics.so ]; then
    cp target/release/libosu_graphics.so osu.Desktop/bin/Release/net10.0/
fi
