#!/usr/bin/env sh
set -eu

./build-rust-graphics.sh
dotnet build -c Release osu.Android/osu.Android.csproj -f net10.0-android -r android-arm64 -m:1
