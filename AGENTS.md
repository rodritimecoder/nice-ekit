# nice-ekit

Zero-allocation VST3/CLAP e-drum sampler in Rust (Roland TD-11, SFZ voices, click-free choking).

## Golden Invariant

The audio thread performs **zero heap allocations and zero disk I/O** — pre-load samples, settings, and voices before `process`; never allocate, lock, or read files in the callback.

## Where Things Live

| Path | Purpose |
| :--- | :--- |
| `src/lib.rs` | nice-plug VST3/CLAP entry, params, audio `process` |
| `src/midi.rs` | MIDI-to-engine events, choke/CC4 routing |
| `src/voice.rs` | Fixed-size 64-voice pool, voice stealing, exponential choke |
| `src/sample.rs` | In-RAM WAV sample bank |
| `src/sfz.rs` | SFZ instrument parser, velocity/round-robin regions |
| `src/settings.rs` | `settings.toml` schema and loading |
| `settings.toml` | Pad mappings, choke groups, velocity curves |
| `kits/default.sfz` | Default kit SFZ mapping |
| `kits/test_kit/` | Test WAV samples |
| `tests/test_engine.rs` | SFZ load, voice pool render and choking tests |
| `Cargo.toml` | Crate manifest (`cdylib` + `lib`) |
| `README.md` | Project face, build and configuration guide |
| `readme-check.json` | Docs-drift profile for `readme-check` |

## Route by Task

| Task | Do this |
| :--- | :--- |
| Build / bundle VST3 + CLAP | `cargo nice-plug bundle nice-ekit --release` (targets: `~/.vst3/nice-ekit.vst3`, `~/.clap/nice-ekit.clap`) |
| Run tests | `cargo test` |
| Config or pad-mapping change | Edit `settings.toml`; schema lives in `src/settings.rs` — there is no `CONTEXT.md` here |
| Kit / sample mapping | Edit `kits/default.sfz` and keep `kits/test_kit/` samples in sync |
| Docs drift / README links | Run `readme-check` with `readme-check.json` (scans `README.md`) |
| Comment baseline | `.kem-no-comments-baseline.json` — ratchet only, no auto-delete |
