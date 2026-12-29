#!/bin/bash
# Builds build/calculator-debug.apk, signed with a local debug key.
# "./build-apk.sh release" builds build/calculator-<version>.apk instead, signed with
# release.keystore and password.txt from $SIGNING_DIR.
set -euo pipefail
cd "$(dirname "$0")"
SDK="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
NDK="$SDK/ndk/30.0.16248370"
BT="$SDK/build-tools/36.0.0"
export JAVA_HOME="${JAVA_HOME:-$HOME/Library/Java/JavaVirtualMachines/temurin-21.jdk/Contents/Home}"
export PATH="$HOME/.cargo/bin:$JAVA_HOME/bin:$PATH"
MIN=26
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
VERSION_CODE=6 # Raise this for every release.
# Keep this computer's folder names out of the app.
export RUSTFLAGS="--remap-path-prefix=$HOME=home"
BIN="$NDK/toolchains/llvm/prebuilt/darwin-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$BIN/aarch64-linux-android$MIN-clang"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$BIN/armv7a-linux-androideabi$MIN-clang"

cargo build --locked --release --lib --target aarch64-linux-android --target armv7-linux-androideabi

OUT=build/apk
rm -rf "$OUT"
mkdir -p "$OUT/lib/arm64-v8a" "$OUT/lib/armeabi-v7a"
cp target/aarch64-linux-android/release/libcalculator.so "$OUT/lib/arm64-v8a/"
cp target/armv7-linux-androideabi/release/libcalculator.so "$OUT/lib/armeabi-v7a/"

mkdir -p "$OUT/assets"
cp LICENSE THIRD-PARTY-LICENSES.txt "$OUT/assets/"
"$BT/aapt2" compile --dir android/res -o "$OUT/res.zip"
"$BT/aapt2" link -o "$OUT/unaligned.apk" -I "$SDK/platforms/android-36/android.jar" \
  --manifest android/AndroidManifest.xml --min-sdk-version $MIN --target-sdk-version 36 \
  --version-code "$VERSION_CODE" --version-name "$VERSION" -A "$OUT/assets" "$OUT/res.zip"
(cd "$OUT" && zip -q -0 -r unaligned.apk lib)
"$BT/zipalign" -f -P 16 4 "$OUT/unaligned.apk" "$OUT/aligned.apk"

if [ "${1:-}" = release ]; then
  DIR="${SIGNING_DIR:-$HOME/Android-Signing-Keys/calculator}"
  KEY="$DIR/release.keystore"
  PASS="file:$DIR/password.txt"
  APK="build/calculator-$VERSION.apk"
else
  KEY="$HOME/.android/debug.keystore"
  if [ ! -f "$KEY" ]; then
    mkdir -p "$HOME/.android"
    keytool -genkeypair -keystore "$KEY" -storepass android -keypass android -alias androiddebugkey \
      -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
  fi
  PASS=pass:android
  APK=build/calculator-debug.apk
fi
"$BT/apksigner" sign --ks "$KEY" --ks-pass "$PASS" --v4-signing-enabled false --out "$APK" "$OUT/aligned.apk"
"$BT/apksigner" verify "$APK"
ls -lh "$APK"
