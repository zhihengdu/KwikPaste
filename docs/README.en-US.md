# KwikPaste Lite

This fork is an offline clipboard manager for Windows and macOS, built with Rust and GPUI. The source targets **2.1.5** (`lite-v2.1.5`). Check [published releases](https://github.com/zhihengdu/KwikPaste/releases/latest) for actual availability. [简体中文](../README.md) · [Changelog](CHANGELOG.md)

Use **Alt+C** on Windows or **Control+Option+C** on Mac to open history. Preferences: **Alt+X** or **Option+X**. Upgrades preserve your shortcuts. Search local text and notes, filter by source, organize groups, pin items and mark favorites.

## Capture and privacy

- New installs and resets default to plain text. Turn on images, HTML/RTF and source icons separately. Existing settings retain their values and older configurations keep their historical defaults. Disabling capture does not delete existing items.
- File copies, including directories and files with text previews, are excluded. Plain path strings are still text. Existing file records are hidden, not erased; full backups can still contain paths.
- No sync, extension host, OCR, online translation, announcements, feedback service, telemetry or automatic updates. Opening a URL explicitly can launch your browser.
- Rules can be toggled independently. Structured detectors have a 256 KiB budget; new regexes and legacy backtracking regexes have a 1 MiB input budget. When an unresolved exclusion or sensitive rule cannot be evaluated safely, capture is refused rather than matching only a prefix. The rule tester accepts up to 10 MiB. Plain paste preserves indentation, trailing spaces and line breaks except for the terminating CRLF of a single tab-separated table row.

## Installation and upgrades

Back up your data and quit the previous instance before installing. On Windows choose x64 or ARM64, run the installer or extract the complete portable ZIP. Keep `portable.txt` and `data` beside `KwikPaste.exe`. Do not run the installed and portable versions together. On Mac choose the Apple Silicon or Intel DMG and drag the app to Applications. Packages use no upstream update signature or Apple notarization. Compare your download against `SHA256SUMS.txt` when supplied.

Windows defaults to `--renderer=auto`: try hardware first, then D3D11 WARP. Exit the app before selecting `--renderer=software` (WARP only) or `--renderer=hardware` (no fallback). WARP still needs a working Direct3D runtime and desktop. See [Windows verification](WINDOWS_NO_GPU.md) and [measurements and limitations](PERFORMANCE_2.1.5.md).

## Local releases

GitHub Actions no longer builds packages. Run `node scripts/release/build-lite.mjs` once on macOS and once on Windows at the same commit. Combine the eight files in `dist/lite-v<version>/` and run `node scripts/release/publish-lite.mjs` to verify them. Only `--draft --sha <full-build-commit>` uploads a draft. Publication is manual. See the [local release checklist](LOCAL_RELEASE.md).

[Development guidelines](../AGENTS.md) · [License](../LICENSE) · [Original project](https://github.com/ManSanDADADA/KwikPaste)
