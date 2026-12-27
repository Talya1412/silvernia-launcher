#!/usr/bin/bash
# P5 packaging: release folder + SFX exe for SilverniaLauncher-2.0.0-preview.1
# usage: package-release.sh [--skip-build]
set -e
cd "$(dirname "$0")/.."
ROOT=$(pwd)
B=/c/Users/hoang/.gemini/antigravity/scratch/silvernia-build
DIST=$B/dist
RELDIR=$DIST/release-folder
VER=2.0.0-preview.1
TRIPLE=x86_64-pc-windows-gnu

export PATH="/c/Users/hoang/.cargo/bin:$PATH"

if [ "$1" != "--skip-build" ]; then
  echo "[pkg] building release binaries (this takes a while)"
  cargo build --release --target $TRIPLE -p silvernia 2>&1 | tail -2
  cargo build --release --target $TRIPLE --bins 2>&1 | tail -2
  cargo build --release --target $TRIPLE -p silvernia-core --bins 2>&1 | tail -2
fi

RT=target/$TRIPLE/release
for exe in silvernia.exe sp-helper.exe sp-sfx-stub.exe silvernia-cli.exe silvernia-mods.exe; do
  if [ ! -f "$RT/$exe" ]; then
    echo "[pkg] MISSING $RT/$exe" >&2
    exit 2
  fi
done

echo "[pkg] assembling release folder"
rm -rf "$RELDIR"
mkdir -p "$RELDIR/resources"
cp "$RT/silvernia.exe" "$RELDIR/SilverniaLauncher.exe"
cp "$RT/silvernia-cli.exe" "$RELDIR/silvernia-cli.exe"
cp "$RT/silvernia-mods.exe" "$RELDIR/silvernia-mods.exe"
# WebView2Loader next to the exe
if [ -f "target/$TRIPLE/debug/WebView2Loader.dll" ]; then
  cp "target/$TRIPLE/debug/WebView2Loader.dll" "$RELDIR/WebView2Loader.dll"
else
  cp "/c/Users/hoang/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webview2-com-sys-0.39.1/x64/WebView2Loader.dll" "$RELDIR/WebView2Loader.dll"
fi
# resources payload — P5: resources/silver payload, no Azur payload
cp -r app/resources/silver "$RELDIR/resources/silver"
# the worktree's silver/bin/sp-helper.exe is the DEBUG+testing harness copy
# (~190MB); the package ships the small release helper instead.
cp "$RT/sp-helper.exe" "$RELDIR/resources/silver/bin/sp-helper.exe"
# drop azur-only payload when present
rm -rf "$RELDIR/resources/silver/apmi" "$RELDIR/resources/silver/apmiv1" "$RELDIR/resources/silver/apmittl" 2>/dev/null || true
find "$RELDIR/resources" -iname "core.azp" -delete 2>/dev/null || true
find "$RELDIR/resources" -iname "azur-*" -delete 2>/dev/null || true
# licenses: electron ships resources/licenses (7-zip, optiscaler, reshade)
# alongside resources/silver/licenses — mirror both.
cp -r app/resources/licenses "$RELDIR/resources/licenses"

echo "[pkg] packing SFX"
mkdir -p "$DIST"
OUTEXE="$DIST/SilverniaLauncher-$VER.exe"
"$RT/sp-helper.exe" pack-sfx --stub "$RT/sp-sfx-stub.exe" --dir "$RELDIR" --out "$OUTEXE" --level 11
sha256sum "$OUTEXE" | tee "$DIST/SilverniaLauncher-$VER.exe.sha256"
ls -la "$OUTEXE"
echo "[pkg] done: $OUTEXE"
