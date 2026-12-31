# Boréal

**An open-source guitar rig: amps, pedals, a cabinet, and a workshop to build your own pedals.**

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-1f7a6d?style=for-the-badge)](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Setup.exe)

Free. Installs the application and the plugins. [How to install](#install)

[![CI](https://github.com/BigDaveP/boreal-vst/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/BigDaveP/boreal-vst/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-2f8f83)](LICENSE)

[Version française](README.fr.md) · [Manual](docs/manual.md)

![Boréal's window: six pedals, a 4x12 cabinet with its microphone, and the FORGE amp](docs/images/window.webp)

Boréal runs as a **VST3** and **CLAP** plugin, and as a **standalone
application** that needs no DAW. It runs on Windows, macOS and
Linux; Windows is the main platform.

> [!NOTE]
> This is an early version. The installers are not signed yet, and Boréal still
> has to be tried in more DAWs and with more sound cards. [Status](#status) has
> the details.

## What's inside

### Four amps

Click the amp's name to go to the next one.

| | |
|---|---|
| <img src="docs/images/forge.webp" width="420" alt="FORGE"> | **FORGE**: three channels, from clean to high gain, with a five-band EQ. |
| <img src="docs/images/rampart.webp" width="420" alt="RAMPART"> | **RAMPART**: two channels of high gain, with tight lows and forward mids. |
| <img src="docs/images/regent.webp" width="420" alt="REGENT"> | **REGENT**: rhythm and lead modes. Its tone controls come before the gain, for a sharp pick attack, and a five-band EQ comes after it. |
| <img src="docs/images/sovereign.webp" width="420" alt="SOVEREIGN"> | **SOVEREIGN**: one channel and two inputs, with the mids up front. It cleans up when you play softly, and EMBER in front takes it to metal. |

### Pedals

| Pedal | |
|---|---|
| **TN-1** | tuner, always listening |
| **CLAMP** | noise gate that acts both before the amp and on the amplified sound |
| **EMBER** | overdrive |
| **RIME** | stereo chorus |
| **WHORL** | stereo phaser |
| **WAKE** | stereo flanger |

Drag pedals into any order, before or after the amp. Those after the amp go in
its effects loop or after the microphone, as you prefer.

### A cabinet and a microphone

The 4x12 cabinet starts from a real impulse response. Drag the microphone
across the speakers and scroll to move it back; the sound follows.

### L'atelier, the pedal workshop

![L'atelier: the circuit of an overdrive, with one filter open](docs/images/atelier.webp)

Start from an empty box or from one of nine Boréal pedals, then change the
circuit while you play. Add parts, move them, shape their curves, and choose
which knob turns what. A pedal is a plain `pedal.json` file with no code in it.
Your project keeps a full copy, so it sounds the same on another computer.

## Install

### Windows

1. **[Download the installer](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Setup.exe)** and open it.
2. If Windows shows a warning, choose **More info**, then **Run anyway**. The
   installer is not signed yet.
3. Open **Boréal** from the Start menu to play right away, or rescan the
   plugins in your DAW.

### macOS

For Apple Silicon and Intel, macOS 11 or newer.

1. **[Download the installer](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Mac.pkg)** and open it.
2. macOS blocks it, because it is not signed by Apple yet. Open **System
   Settings**, then **Privacy & Security**, scroll down and choose **Open
   Anyway**.
3. Open **Boreal** from the Applications folder to play right away, or rescan
   the plugins in your DAW. When macOS asks for the microphone, say yes: that
   is how Boréal hears your guitar.

### Linux

For 64-bit Intel and AMD processors, with glibc 2.35 or newer.

Download the file for your system, then run its command in the folder where it
landed. The .deb also installs when you open it.

| System | File | Command |
|---|---|---|
| Ubuntu 22.04, Debian 12, Mint 21 and newer | [.deb](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Linux.deb) | `sudo apt install ./Boreal-Linux.deb` |
| Fedora | [.rpm](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Linux.rpm) | `sudo dnf install ./Boreal-Linux.rpm` |
| openSUSE Leap 16, Tumbleweed | [.rpm](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Linux.rpm) | `sudo zypper install --allow-unsigned-rpm ./Boreal-Linux.rpm` |
| Arch, Manjaro, EndeavourOS, CachyOS | [.pkg.tar.zst](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Linux.pkg.tar.zst) | `sudo pacman -U ./Boreal-Linux.pkg.tar.zst` |

- **Any other distribution**:
  [download the archive](https://github.com/BigDaveP/boreal-vst/releases/latest/download/Boreal-Linux.tar.gz),
  unpack it and run `./install.sh`. Everything goes in your home folder.

The [manual](docs/manual.md#installing-by-hand) covers installing by hand.

## First sound

1. Plug your guitar into your audio interface. On Windows, use its **ASIO**
   driver with a buffer of 64 or 128 samples.
2. In a DAW, put Boréal on a track, select the guitar's input and turn on
   monitoring. In the application, choose the input when it asks.
3. Open the settings (the gear) and [calibrate the input](docs/manual.md#calibration),
   so that the amps receive the level they expect.
4. Go through the presets with the arrows in the top bar.

## Build from source

You need [Rust](https://rustup.rs); `rust-toolchain.toml` pins the version. On
Linux, first install the packages listed in
[`ci.yml`](.github/workflows/ci.yml).

```sh
git clone https://github.com/BigDaveP/boreal-vst.git
cd boreal-vst
cargo xtask bundle boreal-plugin --release  # Boreal.vst3 and Boreal.clap, in target/bundled/
cargo run -p boreal-app --release           # the application
```

On Windows, `--features asio` adds ASIO to the application. That build needs
LLVM and downloads Steinberg's SDK; see
[installer/README.md](installer/README.md) (in French), which also explains how
to build the installer.

## How the code is laid out

| Path | |
|---|---|
| `crates/boreal-dsp` | the sound: amps, pedals, cabinet, tuner, presets |
| `crates/boreal-blocks` | the engine that plays pedals made of blocks |
| `crates/boreal-atelier` | L'atelier's library, and its link to the website |
| `crates/boreal-gui` | the window |
| `crates/boreal-plugin` | the VST3 and CLAP plugin |
| `crates/boreal-app` | the standalone application |
| `crates/boreal-render` | command line: WAV files through the same chain, and a CPU benchmark |
| `crates/boreal-web` | the engine as WebAssembly, for the website |
| `pedals/` | Boréal's pedals made of blocks |
| `tools/art/` | the scripts that draw the interface |
| `installer/` | the Windows, macOS and Linux installers |
| `docs/` | the manual, the pedal standard and the design notes |

## Contributing

Bug reports and ideas are welcome in the
[issues](https://github.com/BigDaveP/boreal-vst/issues), in English or French.
For a bug, include your system, your DAW, and your sample rate and buffer size.

Before opening a pull request, run what the CI runs:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release
```

The images in `crates/boreal-gui/assets/gen/` are generated: change the scripts
in `tools/art/`, then run `cargo xtask art`.

**To contribute a pedal**, no programming is needed. Follow the
[pedal standard](docs/standard/pedales.md) (in French), then check your pedal
with `cargo xtask pedal pedals/<author>.<pedal>`. It lists the rules that pass
or fail, draws the pedal and renders a sound clip.

The design notes in `docs/` are in French. The code and its comments are in
English.

## Status

| | |
|---|---|
| **Works** | four amps, six pedals, the cabinet and its movable microphone, factory presets, the tuner, L'atelier, the standalone application |
| **Tested** | automated tests on Windows, macOS and Linux, plus the CLAP and VST3 validators |
| **Still to try** | the current build in a real DAW, and with real audio hardware and ASIO. An earlier version was checked in REAPER |
| **Planned** | more pedals, delay and reverb, saving your own presets, signed installers |

Boréal itself adds less than 1 ms of latency, which it reports to the host. A
pedal from L'atelier that saturates adds a little more.

## Privacy

Boréal sends nothing unless you ask it to. It only contacts Boréal's website if
you link L'atelier to it with a code or a key. It then syncs your pedals, never
your sound.

## Code signing policy

*Not active yet: nothing is signed today, and the application to SignPath
Foundation has not been made.*

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

- **What will be signed**: the Windows installer of published releases, built
  by GitHub Actions from this repository. Development installers are not.
- **Roles**: [BigDaveP](https://github.com/BigDaveP) is the author, reviewer
  and approver, and approves every signature by hand.
- **Privacy**: this program will not transfer any information to other
  networked systems unless specifically requested by the user. See
  [Privacy](#privacy).

## License

[GPL-3.0-or-later](LICENSE). The impulse response, guitar recordings and fonts
come from free sources, credited in [ASSETS.md](ASSETS.md).

Boréal's amps and pedals are inspired by familiar styles of gear. The project is
not affiliated with any manufacturer. ASIO is a trademark and software of
Steinberg Media Technologies GmbH.
