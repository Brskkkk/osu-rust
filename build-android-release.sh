#!/usr/bin/env sh
set -eu

./build-rust-graphics.sh
dotnet build -c Release osu.Android.slnf
