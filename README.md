# Calculator

A basic and scientific calculator for Android, written entirely in Rust with [egui](https://github.com/emilk/egui).

<p>
  <img src="docs/basic.png" width="230" alt="Basic mode showing 38,670 ÷ 50,000 = 0.7734">
  <img src="docs/scientific.png" width="230" alt="Scientific mode showing 1 ÷ sin(π × e!)">
  <img src="docs/history.png" width="230" alt="The history of past calculations">
</p>

- Whole expressions with brackets and the usual order of operations
- Trigonometry in degrees or radians, logarithms, powers, roots, factorials and memory
- A history of past calculations that you can carry on from
- No ads, no permissions and no internet access

## Install

You need Android 8.0 or later.

1. Download the `.apk` file from the [latest release](https://github.com/nspatyal/calculator/releases/latest) on your phone.
2. Open it. Android will ask you to allow installs from your browser or file manager, because the app isn't from the Play Store.

In some countries, Android also requires extra steps for apps from developers who haven't verified their identity with Google.

## Build it yourself

You need Rust with the `aarch64-linux-android` and `armv7-linux-androideabi` targets, Java 21, and the Android SDK with
platform 36, build-tools 36.0.0 and NDK 30.0.16248370. The script is written for macOS.

```bash
cargo test
./build-apk.sh
```

This makes `build/calculator-debug.apk`. The calculator logic is in `src/engine.rs` and the screens are in `src/lib.rs`.

## License

[MIT](LICENSE). The libraries it uses are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

This is an independent project, not affiliated with or endorsed by any other calculator's maker.
