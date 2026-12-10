#!/bin/sh
# Needs: Android SDK + NDK, JDK 17, Gradle 8.10, cargo-ndk.
set -eu
cd "$(dirname "$0")/../.."
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a --platform 28 -o apps/photocraft-android/android/app/src/main/jniLibs build --release -p photocraft-android
gradle -p apps/photocraft-android/android assembleDebug
