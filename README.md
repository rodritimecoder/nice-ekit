# nice-ekit

Fast, zero-allocation, low-latency VST3 & CLAP e-drum sampler built in Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug), specifically engineered for **Roland e-kits (TD-11)** with multi-zone cymbals, continuous hi-hat pedal control, and click-free cymbal choking.

---

## ⚡ Features

- **Built for Roland TD-11**:
  - **Snare (PDX-8)**: Head (38), Rimshot (40), Cross-stick (37).
  - **Crash 1 (CY-12C, Dual Zone)**: Bow (49), Edge (55) + Polyphonic Aftertouch Choke.
  - **Ride (CY-13R, Triple Zone)**: Bow (51), Edge (59), Bell (53) + Polyphonic Aftertouch Choke.
  - **Aux / Crash 2**: Bow (57), Edge (52) + Polyphonic Aftertouch Choke.
  - **Hi-Hat (CY-5 + FD-8)**: Continuous CC4 pedal position tracking (Open, Half, Closed) + Foot Chick (44) choke.
- **Click-Free Exponential Choke**:
  - Damps ringing cymbals and hi-hats over a smooth exponential fade (10ms–15ms) rather than a hard zero-cut, completely eliminating DC clicks and pops.
- **SFZ Drum Engine**:
  - Multi-velocity splits with Round-Robin cycling to prevent machine-gunning.
  - Pre-buffers WAV audio into RAM for zero allocations and zero disk I/O on the audio thread.
- **Pre-Allocated 64-Voice Pool**:
  - Fixed-size real-time voice allocation with deterministic oldest/quietest voice stealing.
- **Format Support**:
  - Native **VST3** bundle (`~/.vst3/nice-ekit.vst3`)
  - Native **CLAP** bundle (`~/.clap/nice-ekit.clap`)

---

## 🛠️ Configuration (`settings.toml`)

All mappings, choke groups, and velocity curves are configured declaratively in `settings.toml`:

```toml
[engine]
voice_limit = 64
default_choke_fade_ms = 12.0
sfz_path = "kits/default.sfz"

[pads.snare]
head_note = 38
rim_note = 40
cross_stick_note = 37
velocity_curve = "logarithmic" # "linear", "logarithmic", "exponential"

[pads.crash1]
bow_note = 49
edge_note = 55
choke_group = 2
choke_fade_ms = 12.0

[pads.ride]
bow_note = 51
edge_note = 59
bell_note = 53
choke_group = 3
choke_fade_ms = 15.0

[pads.hihat]
pedal_cc = 4
bow_open_note = 46
bow_closed_note = 42
edge_open_note = 26
edge_closed_note = 22
foot_chick_note = 44
choke_group = 1
closed_threshold = 0.85
```

---

## 🚀 Building & Installing

```bash
# Compile and package both VST3 and CLAP bundles:
cargo nice-plug bundle nice-ekit --release

# Installed targets:
# ~/.vst3/nice-ekit.vst3
# ~/.clap/nice-ekit.clap
```
