#!/bin/sh
# Needs: Android SDK + NDK, JDK 17, Gradle 8.10, cargo-ndk.
set -eu
# Lighter optimisation so the GitHub runner does not run out of memory.
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cd "$(dirname "$0")/../.."
rustup target add aarch64-linux-android

# rfd (desktop file dialogs) has no Android backend: add an empty one.
# The app opens and saves files through MainActivity.java instead.
cargo fetch --target aarch64-linux-android
for f in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/rfd-0.17.*/src/backend.rs; do
cat >> "$f" <<'RUST'

#[cfg(target_os = "android")]
mod android_stub {
    use super::*;
    use crate::{FileDialog, FileHandle, MessageDialog, MessageDialogResult};
    use std::path::PathBuf;

    impl FilePickerDialogImpl for FileDialog {
        fn pick_file(self) -> Option<PathBuf> { None }
        fn pick_files(self) -> Option<Vec<PathBuf>> { None }
    }
    impl FolderPickerDialogImpl for FileDialog {
        fn pick_folder(self) -> Option<PathBuf> { None }
        fn pick_folders(self) -> Option<Vec<PathBuf>> { None }
    }
    impl FileSaveDialogImpl for FileDialog {
        fn save_file(self) -> Option<PathBuf> { None }
    }
    impl MessageDialogImpl for MessageDialog {
        fn show(self) -> MessageDialogResult { MessageDialogResult::Cancel }
    }
    impl AsyncFilePickerDialogImpl for FileDialog {
        fn pick_file_async(self) -> DialogFutureType<Option<FileHandle>> { Box::pin(async { None }) }
        fn pick_files_async(self) -> DialogFutureType<Option<Vec<FileHandle>>> { Box::pin(async { None }) }
    }
    impl AsyncFolderPickerDialogImpl for FileDialog {
        fn pick_folder_async(self) -> DialogFutureType<Option<FileHandle>> { Box::pin(async { None }) }
        fn pick_folders_async(self) -> DialogFutureType<Option<Vec<FileHandle>>> { Box::pin(async { None }) }
    }
    impl AsyncFileSaveDialogImpl for FileDialog {
        fn save_file_async(self) -> DialogFutureType<Option<FileHandle>> { Box::pin(async { None }) }
    }
    impl AsyncMessageDialogImpl for MessageDialog {
        fn show_async(self) -> DialogFutureType<MessageDialogResult> { Box::pin(async { MessageDialogResult::Cancel }) }
    }
}
RUST
done

cargo ndk -t arm64-v8a --platform 28 -o apps/photocraft-android/android/app/src/main/jniLibs build --release -p photocraft-android
gradle -p apps/photocraft-android/android assembleDebug
