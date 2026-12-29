#!/bin/sh
# CI guard: RELEASE binaries must not contain any test-only override
# strings. testenv::var compiles out unless debug_assertions/testing, so a
# release build carrying these strings means the gating broke.
set -e
cd "$(dirname "$0")/.."
TGT=target/x86_64-pc-windows-gnu/release
if [ ! -f "$TGT/silvernia.exe" ] || [ ! -f "$TGT/sp-helper.exe" ]; then
  echo "building release binaries first..."
  cargo build --release --target x86_64-pc-windows-gnu
  cargo build --release --target x86_64-pc-windows-gnu -p silvernia
fi
fail=0
needles="SILVERNIA_SP_UPDATE_PUBKEY SILVERNIA_MODULUS_BASE SILVERNIA_SP_UPDATE_BASE SILVERNIA_DL_EXTRA_HOSTS SILVERNIA_GB_API_BASE SILVERNIA_NEXUS_GRAPHQL SILVERNIA_NEXUS_API_BASE SILVERNIA_TRANSLATE_BASE SILVERNIA_RESOURCES SILVERNIA_DOCUMENTS_DIR AZUR_USERDATA SLN_HELPER_RECORD SLN_TEST_LOCALAPPDATA SLN_HOST_SCRIPT SLN_HOST_LOG SP_TEST_OFFLINE SP_DOCUMENTS_DIR SILVERNIA_TESTENV"
for bin in silvernia.exe sp-helper.exe silvernia-cli.exe silvernia-mods.exe sp-sfx-stub.exe; do
  BIN="$TGT/$bin"
  if [ ! -f "$BIN" ]; then
    echo "FAIL: missing release binary $BIN"
    fail=1
    continue
  fi
  for needle in $needles; do
    if grep -q -a "$needle" "$BIN"; then
      echo "FAIL: $bin contains test override string: $needle"
      fail=1
    fi
  done
done
if [ "$fail" = 0 ]; then
  echo "OK: release binaries contain no test-only override strings"
fi
exit $fail
