# Current release work

The next Pd release is 0.1.1, including native array feedback, automatic Run/DSP startup, and the interactive waveform demo. The BLE-to-LAN relay and IPC recovery diagnostics live in `vendor/emidi-upstream` on `feat/ble-lan-relay`; Visible Dave consumes their published e_midi release. The iceoryx2 crash fixes and reproducer are submitted separately in https://github.com/eclipse-iceoryx/iceoryx2/pull/2339 and are not vendored into this release.

## Earlier review notes

# Outstanding upstream changes

Update: e_midi BLE changes are published as `0.3.1` through release-plz
([release PR #5](https://github.com/davehorner/e_midi/pull/5), release commit
`4da40d169943c5b149d57e0abe07a50025d43897`). Master and develop are aligned.
The bluest fix is in [upstream PR #51](https://github.com/alexmoon/bluest/pull/51).
Visible Dave main at `397b2e8` now uses registry e_midi `0.3.1` and the exact
bluest fix commit, with no local e_midi override. Desktop/WASM checks, optimized
WASM build and Android APK build pass. Exempt Android media controls were tested
on the phone: Play/Pause work and the paused notification remains visible.
The sections below retain the original review inventory and release guidance.

Reviewed 2026-12-11. This is a source/release review, not a push or publication.
The three Pd crates at `0.1.0` and e_midi at `0.3.0` were verified on crates.io
and are not yanked. The BLE development changes are not in those releases.

## Source locations and baselines

| Project | Working source | Review baseline |
| --- | --- | --- |
| gpui-pd | This repository | Current tracked HEAD |
| e_midi | `vendor/1-visible-dave/vendor/e-midi` | `release/pd-0.3.0`, `4c8b143` |
| Visible Dave | `vendor/1-visible-dave` | Release checkout `0696b2a` |
| bluest | `vendor/1-visible-dave/vendor/bluest` | Vendored registry `0.7.0` |

The root ignores `vendor/`. Its status does **not** include the application or
BLE changes. Those development directories have no nested Git checkout. They
must be transferred into their owning repositories before committing/pushing.
Compare text with normalized line endings: raw hashes misleadingly report many
unchanged viewer and atlas files as modifications.

The main `C:\w\e_midi` checkout is on `develop` at `9cc2f11` and still declares
`0.2.0`. The separate release worktree at
`C:\Users\dhorner\.codex\worktrees\emidi-pd-release\e_midi` contains `4c8b143`.
Reconcile these branches before landing new playback work; do not overwrite the
main checkout's unrelated untracked files or copy old versions over the release.

## e_midi changes

Land the reusable transport work in [davehorner/e_midi](https://github.com/davehorner/e_midi):

- New `src/peer_transport.rs` and `src/follower_transport.rs`: platform-independent
  host/follower adapters, per-client identities, queues and clock handling.
- New `src/ble_transport.js`: browser BLE v2 framing, compact probes, bounded
  GATT operations, cross-tab coordination, background heartbeat and page-local
  connection reuse.
- New `src/ble_bridge.rs`: loopback access to an existing native BLE link,
  per-tab channels, origin/Host/token checks, acknowledged writes and slow-client
  isolation. Production origins are supplied by the embedding app.
- Integrations in `lib.rs`, `browser.rs`, `browser_session.rs`, `network.rs`,
  `session.rs`, and audio/browser playback paths; browser bridge picker bindings.
- New `tests/ble-transport.test.mjs`, extended browser-audio tests, and native
  transport/bridge tests.

There are additional changes against the `0.3.0` release in Pd playback,
catalog/assets, cue/meter code and examples. Review these independently when
transferring the transport work; this is more than a two-file BLE patch.

Preserve the release manifest's explicit package `include` allowlist. Add the
three new Rust/JS transport modules, bridge module and BLE tests explicitly.
The development manifest currently omits the allowlist; do not copy that omission
into the canonical crate. Preserve required-feature declarations for examples.
Do not import workspace-only lockfile/path changes or e_midi_shared version and
changelog differences merely because they differ in the vendor copy.

Add an Unreleased changelog entry, run package-file checks, and release a new
e_midi version through **release-plz**. The local `0.3.0` label cannot be used to
publish these additions over the existing crate.

## Visible Dave changes

Land application work in
[davehorner/1-visible-dave](https://github.com/davehorner/1-visible-dave):

- New native platform adapters `crates/viewer/src/ble_clock.rs` and
  `ble_native.rs`; BLE feature/dependencies in the viewer manifest.
- GPUI Host/Join dialogs on native platforms and direct device selection on WASM,
  including the desktop bridge picker, in `ui.rs`, `music_page.rs`, `music.rs`
  and `lib.rs`.
- Android GATT hosting/joining, compact clock replies, multiplexed logical
  clients and permission/lifecycle handling in `MainActivity.java` and the
  Android manifest.
- Application README and `docs/ble-protocol.md` with the tested behavior and
  remaining platform limitations.
- Workspace patches, lockfile and the patched bluest source until its fix is
  available upstream. Keep the e_midi development override only until the new
  crate is published, then update the consumer pin to that release.

The release workflow also differs from the release checkout. Review that change
as a separate release concern. The earlier v0.7.0 workflow built native artifacts
but failed during Sigstore/Rekor signing; that release did not contain BLE.
Do not move the existing tag to include this work.

## bluest fix

The vendored `0.7.0` changes Windows service discovery in
`src/windows/service.rs` to call
`OpenAsync(GattSharingMode::SharedReadAndWrite)` before characteristic discovery,
accepting `Success` and `AlreadyOpened`. This addresses sharing violations when
native Windows and Web Bluetooth use the same service. Submit that focused fix
to [alexmoon/bluest](https://github.com/alexmoon/bluest), retaining its notices.
It does not by itself fix Chrome's last-document discovery lifecycle; the
application bridge addresses that separate case.

## gpui-pd changes

The tracked engine fix in `crates/pd-engine-sys/build.rs` selects
`HAVE_MACHINE_ENDIAN_H` on macOS/iOS. It needs its own source commit and crate
release; editing Visible Dave's workflow alone does not update published
pd-engine-sys. Windows checks cannot validate Apple cross-compilation.

The three untracked `scripts/test-emidi-cli-*.py` files exercise CLI rejection,
playback and natural song endings. They currently hardcode a vendored executable
path and catalog indices. Move them to e_midi's test tooling and make those
inputs configurable before treating them as portable upstream regressions.

## Validation and remaining checks

Completed locally:

- Four native bridge tests and 21 browser/audio tests pass.
- Native desktop build and optimized WASM build pass.
- Android host with Windows native plus two Chrome tabs reaches three ready
  logical clients; Fuego shows active stereo meters.
- Windows-first and direct Chrome-first both connect. Last-tab reload and
  closure followed by a fresh page reconnect while Windows remains joined.
- Disconnecting the native player preserves active bridged browser clients.
- A recovered browser pause request pauses Android and WASM at displayed 0:11.
- Final optimized graph `7b16de6ae3b8f8a6c12db872` smoke-tested with two ready
  clients joined to paused Fuego.

Before release: exercise public HTTPS loopback permission prompts, rerun package
verification after transfer to canonical repositories, verify CI/platform
builds, and rebuild the consumer against the actual newly published crate.
Firefox and macOS/Linux BLE hardware, large physical groups and measured acoustic
alignment remain untested. The desktop process must remain running for bridged
clients. Detailed local observations are in `target/ble-role-verification.json`;
generated target files are not publication inputs.

## Landing order

1. Commit/release the Pd Apple build fix independently as needed.
2. Reconcile e_midi's release/develop history; land transport/playback changes,
   docs and packaged tests, then use release-plz.
3. Submit the focused bluest change upstream; retain a reviewed vendor patch
   until an upstream version is available.
4. Land Visible Dave's adapters/UI/Android changes, update its e_midi pin, run
   final device/Pages checks, then prepare a new application release.

Stage explicit source paths. Do not stage DICOM, unrelated media, generated
builds, credentials, test profiles or the entire development vendor directory.
