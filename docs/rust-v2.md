# Silvernia Launcher v2 (Rust/Tauri port)

Workspace layout:

- root package `silvernia-launcher` — legacy binaries (`sp-helper`, `sp-sfx-stub`, `silvernia-cli`), unchanged
- `crates/silvernia-core` — pure library: game detection, config, readers (read-only channel implementations), workshop merge/overlay, mod library scan; no tauri dependency; the mod engine of section 4 plugs in here
- `app/` — Tauri 2.13.1 application shell (gnu toolchain): window, drag regions, single-instance, ipc dispatch, child-webview tabs
- `tools/prepare-ui.mjs` — extracts the 1.7.6.11 renderer from the production app.asar into `app/ui/` (git-ignored), inserts `bridge.js`
- `app/bridge.js` — preload shim: fake `require("electron")` (ipcRenderer/contextBridge/webUtils), window drag, native file drop mapping, `<webview>` element shim backed by Tauri child webviews
- `tools/contract/` — golden recorder/comparer: goldens recorded from the Electron test instance, comparer replays every call against the Tauri app over CDP and diffs normalized JSON

## Mod engine (reworked, tx-based)

All mutations (install/replace/enable/disable/remove/rename/priority/loadout/bisect/undo)
go through one journaled primitive `run_tx(ops: Vec<FsOp>)` in `crates/silvernia-core/src/mods/tx.rs`:

- FsOp = Move | CopyVerified | Trash | MkDir | WriteFile | RemoveFile.
- Journal `<userData>/silver/mods-v2/journal/<txid>.json` append-only JSON lines:
  intent, op-begin (with pre-state absent|sha256+size|dir, backup path, and the
  mkdir parent chain), backup-done, op-done, commit (embeds the full receipt).
  Flushed before every filesystem mutation.
- Backups `<backup_volume_root>/.silvernia-tx/<txid>/` on the game volume.
- Rollback is state-driven and idempotent: backup on disk -> restore; pre absent ->
  remove what the tx created; pre present and hash matches -> already fine; anything
  else = unrecoverable, journal + backups kept and an error returned (never deletes
  a backup root while rollback failed). Recorded mkdir parents are removed again if empty.
- Recovery (`recover_pending`) scans journals on startup: committed -> write the receipt
  from the commit record, finish deferred trash, clean backups; uncommitted -> roll back.
- Commit is the point of no return: backup root removed completely.
- Trash ops go through the `TrashBin` trait (Windows: SHFileOperationW FOF_ALLOWUNDO
  recycle bin; tests fake it). RemoveFile on dirs is non-recursive and empty-only.
- Injected faults (`TxFault`) simulate process death: no in-process rollback, the
  journal is left exactly as it was; a fresh `recover_pending` must finish or undo.

Engine rules (see inspect.rs/plan.rs):
- mod.ini in a pak folder -> SpfMod: pak set + mod.ini + preview/assets stay together
  in the mod folder under AuroraMods; only type=logic packs go to _SPF/logic.
- IoStore: pak+utoc+ucas must be complete; orphans and partial sets are blocking warnings.
- ue4ss lua keeps the real relative tree under Mods/<name>; asi keeps plugins/ tree.
- Nested archives (depth 2) are inspected; unknown files are listed, never ignored.
- sanitize_rel rejects leading slashes, <>|?*, NTFS streams, superscript COM1-likes,
  reserved names, traversal; duplicate detection uses Unicode NFC + case folding.
- plan: replace only when a receipt owns the destination (hash match) or allow_replace
  lists it; identical content = skip-identical; otherwise blocking conflict-existing-file.
  Two units mapping to the same destination = blocking. conflicts are computed after
  staging extraction with real sha256 (tri-state yes/no/unknown).
- Engine.ini/GameUserSettings.ini are section-merged (merge_ini_text), never overwritten.

Tests: `cargo test -p silvernia-core --lib` - 46 tests incl. 23-point process-death
crash injection (before/after tree hash equality incl. empty dirs), crash-during-recovery
idempotency, force-disable recycle-bin preservation, and per-item regression tests.


## Write harness (stage 2 method)

`tools/contract/write.cjs`: per scenario — copy the write fixture twice, invoke the
channel in the Electron test instance on copy1 and the Tauri app on copy2 over CDP,
then compare normalized return value, emitted events and the full tree diff of
profile+game+library (ignoring only declared volatile noise). Host seam
(`crates/silvernia-core/src/host.rs`): every side effect outside the fixture
(dialogs, spawn incl. PowerShell stdout capture, registry, shortcuts, recycle bin,
quit, network) goes through the injectable `Host` trait; testing builds use the
recording fake.

Current status: **24/24 original scenarios MATCH** (both return and events and tree):
apply-restart, backup-create, backup-delete, bulk-disable, extra-delete, extra-toggle,
meta-set-hidden, meta-set-note, nexus-key, queue-flush, queue-remove-clearall,
queue-remove-one, rename-basic, rename-notfound, set-priority, shots-delete,
toggle-already-enabled, toggle-disable, toggle-enable, toggle-invalid, toggle-notfound,
uninstall-enabled, uninstall-notfound, ws-dismiss. Small-channel scenarios:
mod-preview found/notfound MATCH; error-path scenarios for mod-shortcut/pick-sources/
pick-library added.

Harness normalization notes (all narrow, documented in write.cjs):
- copy roots (incl. JSON-escaped `\` doubled-backslash variants), epoch ms, ISO
  timestamps, queue/extra/backup ids, snapshot folder names, `enc:` DPAPI ciphertext
  (non-deterministic IV even across two Electron runs), and the library-path sha256
  digests (`<L>` — preimage is the lowercase resolved library path) are scrubbed.
- 64-hex filenames in silver-mod-paths are path-normalized to `<H>`.

Key Electron semantics the port reproduces (verified byte-exact through the harness):
- `silver-mod-paths` files: `ZA` writer = JSON.stringify(x, null, 4) + trailing CRLF,
  tmp+rename; `.enabled` item keys sorted, written only when the sorted set changed;
  item key = sha256 of lowercase `JSON.stringify([name, stem])`; order-file name =
  sha256 of lowercase `JSON.stringify([resolve(game), resolve(lib)])`; remember()
  rebuilds the enabled set per the exclusive/toggle rules and rewrites the order file
  for toggle/preset/archive/folder/files/delete/recover/relocate.
- workshop-installed.json object deletion preserves insertion order (serde_json
  preserve_order `shift_remove`, not the default swap-remove).
- error envelopes use the Electron shapes/codes (`io` for duplicate-enable and
  missing-mod, Vietnamese text in both slots where Electron does that).
- apply-restart: taskkill + 15 s wait through the host seam, flush with reason
  `apply-restart`, then the relaunch attempt. Deviation: the launcher validation
  chain (Ni/app.conf.dat metadata, Ks region/platform match, Rh scan) is part of
  fast-launch (P4); no launcher validates without it, so the summary carries the
  exact Electron invalid-path launchErr instead of a real relaunch.
- queue watcher: implemented in the app shell — 2.5 s poll, flush with reason
  `game-exit` once the game exits, emits `silver:mod-queue-applied` when anything
  was applied or failed; QUEUE_APPLYING/QUEUE_RESTARTING guard flags shared with
  the channel paths (flush sets APPLYING for its own duration, as `_wsFlushQueue`).

## Channel status

Registry total: 71 channels — Ported: 63, Pending: 3. Comparer (freshly recorded goldens, 2026 regression pass): state A OK=43 DIFF=2, state B OK=43 DIFF=2, state C see below — the 2 diffs in each are the proven-inherent live-network workshop drift (item counts/notice) and the workshop-detail modulus-cache miss.

| channel | kind | status |
|---|---|---|
| `sp:toolbox:status` | Read | Ported |
| `sp:toolbox:detect` | Read | Pending |
| `sp:toolbox:access` | Read | Ported |
| `sp:toolbox:check-modules` | Read | Ported |
| `sp:toolbox:diagnostics` | Read | Ported |
| `sp:toolbox:freecam-config` | Read | Ported |
| `sp:toolbox:vi-config-get` | Read | Ported |
| `sp:toolbox:vi-manifest` | Read | Ported |
| `sp:toolbox:mods` | Read | Ported |
| `sp:toolbox:fast-launch` | Write | Pending |
| `sp:filters:status` | Read | Ported |
| `sp:filters:check` | Read | Ported |
| `sp:filters:previews` | Read | Ported |
| `sp:filters:latest-screenshot` | Read | Ported |
| `sp:presets:status` | Read | Ported |
| `silver:workshop` | Read | Ported |
| `silver:workshop-detail` | Read | Ported |
| `silver:workshop-comments` | Read | Ported |
| `silver:workshop-installed` | Read | Ported |
| `silver:workshop-auto-download` | Read | Ported |
| `silver:workshop-has-nexus-key` | Read | Ported |
| `silver:extra-mods-list` | Read | Ported |
| `silver:everlight-config` | Read | Ported |
| `silver:mod-queue-get` | Read | Ported |
| `silver:mod-conflicts` | Read | Ported |
| `silver:mod-meta-get` | Read | Ported |
| `silver:backup-list` | Read | Ported |
| `silver:screenshots-list` | Read | Ported |
| `silver:screenshot-thumb` | Read | Ported |
| `silver:proxy-dll-status` | Read | Ported |
| `silver:launch-args-get` | Read | Ported |
| `silver:fps-osd-get` | Read | Ported |
| `silver:auto-repair-scan` | Read | Ported |
| `silver:auto-repair-log` | Read | Ported |
| `silver:security-status` | Read | Ported |
| `silver:app-update-check` | Read | Ported |
| `silver:app-update-prefs-get` | Read | Ported |
| `silver:gh-star-status` | Read | Ported |
| `silver:agent-bridge-status` | Read | Ported |
| `silver:translate-text` | Read | Ported |
| `silver:gemini-key-get` | Read | Ported |
| `silver:event-log` | Read | Ported |
| `silver:smart-detect-game` | Read | Ported |
| `mods:workshop-cached` | Read | Ported |
| `mods:workshop-liked` | Read | Ported |
| `mods:workshop-updates` | Read | Ported |
| `mods:status` | Read | not applicable |
| `mods:summary` | Read | not applicable |
| `mods:lua-status` | Read | not applicable |
| `filters:check` | Read | Ported |
| `filters:status` | Read | not applicable |
| `toolbox:status` | Read | Ported |
| `toolbox:detect` | Read | Pending |
| `toolbox:check-modules` | Read | Ported |
| `toolbox:diagnostics` | Read | Ported |
| `workshop:account` | Read | Ported |
| `workshop:center` | Read | not applicable |
| `sp:toolbox:mod-overlay` | Read | Ported |
| `sp:toolbox:get-lang` | System | Ported |
| `sp:toolbox:set-lang` | Write | Ported |
| `toolbox:get-lang` | System | Ported |
| `toolbox:set-lang` | Write | Ported |
| `sp:toolbox:window` | System | Ported |
| `toolbox:window` | System | Ported |
| `silver:clipboard-write` | System | Ported |
| `sp:toolbox:open-link` | System | Ported |
| `toolbox:open-link` | System | Ported |
| `sp:toolbox:open-path` | System | Ported |
| `toolbox:open-path` | System | Ported |
| `sp:toolbox:open-web-url` | System | Ported |
| `silver:open-external` | System | Ported |

## Build
The first `cargo` on PATH in fresh shells is the MSVC one in `C:/Program Files/Rust stable MSVC 1.99/bin` and fails to link for this workspace. Build with the gnu toolchain:

```
rustup run stable-x86_64-pc-windows-gnu cargo build --target x86_64-pc-windows-gnu
```

Note: `rustup run` alone does not put the toolchain's `rustc` first on PATH, and cargo spawns `rustc` from PATH — if the MSVC rustc shadows it, the build fails with `can't find crate for std`. Prepend the toolchain bin instead:

```
PATH="$HOME/.rustup/toolchains/stable-x86_64-pc-windows-gnu/bin:$PATH" cargo build --target x86_64-pc-windows-gnu
```

Do not change machine-wide toolchain/PATH settings.

## Notes
- `sp:toolbox:fast-launch` launches the game: Write/Pending, belongs to the section-4 mod engine.
- `mods:status`, `mods:summary`, `mods:lua-status`, `workshop:center`, classic `filters:status` are not applicable to the silver UI: the golden trace of a full UI crawl never invoked them. The renderer bundle does contain `workshopCenter`/`luaStatus` call sites, but in components the silver navigation never mounts (they belong to the unreachable classic/Azur-edition pages).
- `sp:toolbox:detect`/`toolbox:detect` stay Pending: the Electron `Th` detector closure (registry/uninstall/run-history/shortcut/TapTap/drive scanning with launcher-exe parsing) is large and `silver:smart-detect-game` covers the interactive use; porting `Th` is tracked for the mod-engine phase.

- Read channels return the `{ok, value}` / `{ok, error}` envelope; raw channels (get-lang/set-lang/window) return raw values, matching the Electron preload contract.
- Pending channels answer `{ok:false, error:{code:"unsupported"}}` so the renderer can tell them apart from failures.
- The comparer normalizes volatile values: timestamps, mtimeMs/elapsedMs, download counters, fixture path prefixes, and the silvernia-cli.exe install path.

## Known gaps (checkpoint review)

- Ini-merge undo: implemented via pre-merge bytes kept in the receipt (restores exact
  previous bytes when the file is unchanged since the merge).
- asi install plans carry a blocking `extra-registry-not-ported` entry: the 1.7.6.11
  extra-mods registry (`_wsInstallExtraFromPath`) is not ported.
- plan.conflicts is `unknown` with the unreadable list whenever any deployed container
  (.utoc) exists, because the engine has no utoc index parser yet; `no` only when zero
  containers exist. The synthetic-utoc index parser from the Electron conflicts channel
  is still only in `mods_scan`/`conflicts.rs`, not in the plan path.
- Download/update queue (Range/ETag resume, retry/backoff, concurrency 2, hash+size
  verification, local-HTTP-server tests): not implemented — `queue::process_queue`,
  `queue::enqueue_download` and `updates::download_update` refuse with `not-implemented`.
- Crash injection: install tx 23 points with before/after tree equality incl. empty
  dirs; enable/disable/remove/rename/loadout 30 points each with consistency checking
  (recovery error-free, no torn pak sets). The strict before/after tree-equality harness
  is only applied to install so far.
- Library-ops crash consistency does not yet cover update transactions (queue missing).
- Junction test covers canonical_parent_check through the junction; the reparse check
  does not fire when the allowlisted root itself is a junction (base canonicalizes away) —
  roots are expected to be validated at a higher level.
- SPF detection/management (needs: spf, user-supplied file) not implemented.
- Loadout/enable/disable crash points cover record boundaries but not crash-during-recovery
  for those op types (install only).

## Stage 2/P1 continuation (this session)

Implemented:
- core::net::download — .part file, Range+If-Range/ETag resume, 5 tries exponential
  backoff+jitter, https host allowlist (gamebanana/nexus/modulus + env testing override
  SILVERNIA_DL_EXTRA_HOSTS), size+sha256 verification, cancel token, progress callback,
  global concurrency semaphore of 2. Tests against a local in-process HTTP server.
- src/workshop.rs moved into silvernia-core as workshopdl (root crate re-exports; CLI
  unchanged). Base URLs overridable in testing: SILVERNIA_GB_API_BASE / SILVERNIA_NEXUS_API_BASE
  / SILVERNIA_TRANSLATE_BASE. stream_download now routes through core::net::download.
- `_wsInstallOne` ported (writes/wsinstall.rs): gbUrl/nexus download in-process, queue-when-
  running-and-enabled, title resolution chain, raw-pak folder wrapping, extra fallback,
  cover preview, auto-enable/queue, installed registry, cleanup. Channels wired:
  silver:workshop-install, silver:workshop-auto-download (candidate modes notice/updates/
  installed-updates/all exact), ws-update in the queue flush (resolves mod record from the
  merged cache).
- mods::queue: enqueue_download (eager host validation) + process_queue through
  core::net::download; updates::download_update + 2-version store implemented (injectable
  fetcher). The not-implemented refusals are gone.
- tI actions archive/folder/files ported (mods/tiimport.rs): pak-set grouping (bg), naming
  (oS), validation needs-confirm (aS zh/vi texts exact), dedup `name (N)`, onExists
  rename/replace/conflict, symlink rejection; placement through run_tx. preview/open/
  openGameMods/openGroup wired in the writes engine (Gg preview write exact: magic-sniff,
  8MB cap, tmp+rename, stale preview cleanup).
- ExtraRegistry trait (mods): plan emits `extras` units for asi when a registry is in the
  PlanCtx; blocking refusal only when no registry is available. apply_extras runs them.
  Deviation: registry file copies are validated but not individual journaled FsOps.
- mods::iostore: the `_wsScanModAssets` latin1 container scan shared; compute_conflicts is
  now tri-state (unknown + unreadable list when any enabled container is io-unreadable).

Still open (precise state):
- Everlight deployment (hot reload components) — `everlight-install` still refuses; actions
  loader/autoReload/liveSync/liveKeys/hotReload depend on it.
- tI actions preset/relocate/recover not yet ported (refuse `unsupported`).
- SPF detection/management (item 4) not started.
- tiops.rs direct deletion leftovers (item 6) partially fixed earlier; engine.rs/backup.rs
  direct deletes audited but not all routed.
- Harness: differential scenarios for the new write paths + local fixture server mocking
  on both sides (item 7) not started; harness flakiness root cause (item 8) not diagnosed.

## DLSS5 install engine (writes/gfx/dlss5.rs) — journal/run_tx interplay

The `wh` engine is ported 1:1 from Electron and deliberately does NOT use run_tx.
Rationale: Electron's own journal (`Binaries/Win64/.sp-dlss5/journal.json` phases
preparing→pending→installed, plus the committed record `sp-dlss5-install.json`)
is itself the crash-recovery authority — a user may install with 1.7.6.11 and
restore with v2 or vice versa, so the on-disk format must be byte-identical and
single-sourced. Nesting a second (run_tx) journal underneath would create two
conflicting recovery records for the same mutations. Instead every wh file
mutation is atomic on its own exactly as in Electron: `Be` copies to a
`.sp-<uuid>.tmp` sibling, sha256-verifies, then renames over the target; `MA`/
`ZA` write text/JSON the same way (ZA: 4-space indent + trailing CRLF).
The phase transitions (journal write → stage/backup → verify je() → deploy →
commit record → cleanup) order the atomic steps so a crash at any point is
either fully rolled back by `recover`/`eo` or resumed by `uninstall`, exactly
as in 1.7.6.11. Verified by tests in crates/silvernia-core/tests/dlss5_engine.rs
(install/uninstall roundtrip byte-exact, foreign-runtime conflict, interrupted
recover, idempotency, not-installed, missing-payload).
