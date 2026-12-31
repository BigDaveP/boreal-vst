# Boréal manual

[Back to the README](../README.md) · [En français](../README.fr.md)

- [Installing by hand](#installing-by-hand)
- [Which format for which DAW](#which-format-for-which-daw)
- [Setting up the track](#setting-up-the-track)
- [The window](#the-window)
- [Choosing pedals](#choosing-pedals)
- [L'atelier](#latelier)
- [The TN-1 tuner](#the-tn-1-tuner)
- [CLAMP, the noise gate](#clamp-the-noise-gate)
- [The application](#the-application)
- [Settings](#settings)
- [Calibration](#calibration)
- [Rendering files with boreal-render](#rendering-files-with-boreal-render)

## Installing by hand

On Windows, the installer puts everything in place, and the language you choose
on its first screen becomes the interface's. To do without it, sign in to
GitHub, open a successful
[CI run](https://github.com/BigDaveP/boreal-vst/actions/workflows/ci.yml),
download and unzip the `boreal-windows` artifact, then copy, with administrator
rights:

- `Boreal.vst3`, which is a folder, to `C:\Program Files\Common Files\VST3`;
- `Boreal.clap` to `C:\Program Files\Common Files\CLAP`.

macOS and Linux have installers too ([README](../README.md#install)). By hand,
from the `boreal-macos` and `boreal-linux` artifacts, the folders are:

| | VST3 | CLAP |
|---|---|---|
| macOS | `/Library/Audio/Plug-Ins/VST3` | `/Library/Audio/Plug-Ins/CLAP` |
| Linux | `~/.vst3` | `~/.clap` |

To uninstall on macOS, put `Boreal` from the Applications folder in the trash,
and `Boreal.vst3` and `Boreal.clap` from the two folders above. On Linux, run
`sudo apt remove boreal`, or the archive's `./uninstall.sh`. Your settings and
your pedals stay.

Then rescan the plugins in your DAW.

## Which format for which DAW

| DAW | VST3 | CLAP |
|---|:-:|:-:|
| Ableton Live | yes | |
| Bitwig | yes | yes |
| Cakewalk | yes | |
| Cubase | yes | |
| FL Studio | yes | yes |
| REAPER | yes | yes |
| SoundCraft | | yes |
| Studio One | yes | |

This table says which formats each DAW can load, according to its publisher's
documentation in December 2026. It is not a list of DAWs Boréal was tested in.
An earlier version was checked in REAPER 7.86, in both formats: the Linux build,
and the Windows build under Wine. What came after has not been checked in a DAW
yet.

## Setting up the track

**Driver.** On Windows, choose your interface's **ASIO** driver in your DAW's
audio preferences, with a buffer of **64 or 128 samples**. The driver belongs to
the DAW, not to the plugin. At the bottom of its settings, Boréal shows the
host's sample rate and block size, and its own latency.

**Input.** Select the guitar's input on the track, turn on monitoring, and put
Boréal on the track. If the input is mono, that is all. If it is stereo, tell
Boréal where the guitar is: settings → **Guitar input** → **Left**, **Right** or
**Sum**.

## The window

The top bar holds the presets, the live tuner, the VU meters and the output
volume. Below are the pedals, then the cabinet and the amp.

| Gesture | Effect |
|---|---|
| Arrows in the top bar | go through the presets |
| Drag a knob up or down | turns it; its value shows below |
| **Shift** while dragging | ten times finer |
| Double-click a knob | back to its default |
| Scroll on a knob | 1% per step |
| Click a pedal's rubber pad or footswitch | turns the pedal on or off |
| Drag a pedal | moves it, to the other side of the amp too (the TN-1 stays first) |
| **Add a pedal** | opens the pedal browser |
| Click the amp's name | goes to the next amp |
| **I**, **II**, **III** on FORGE | choose the channel; the six large knobs show its settings |
| **EQ** switch on FORGE and REGENT | turns the graphic EQ on |
| Click **BRIGHT**, **SHIFT** or **DEEP** on REGENT | pulls the knob above it out, or pushes it back |
| Click input **I** or **II** on SOVEREIGN | plugs the guitar in there: **I** has more gain, **II** is cleaner and fuller |
| Drag the microphone | moves it across the cabinet |
| Scroll on the cabinet, or **Shift** and drag the microphone | moves it closer or farther |
| Double-click the microphone | puts it back |
| **Amp's loop** / **After the mic** | where the pedals after the amp are connected |
| **T**, the tuning fork or the note display | opens and closes the tuner |
| The gear | opens the settings |
| **Esc** | puts back the pedal you hold, clears the search, then closes what is open |

If a key does nothing, click in Boréal's window first: the host has the
keyboard.

The VU meters show the average level at the input and the output. 0 VU is
−18 dBFS by default.

**Amp's loop or after the mic?** In the loop, the pedals sit between the preamp
and the power amp, as on a real head. After the mic, they work on the finished
sound, as studio effects do. The choice shows once a pedal is after the amp.

## Choosing pedals

**Add a pedal** opens the browser. Your whole chain stays in view at the top.

- The pedal you pick is heard in the chain at once, without being saved.
  **With** and **Without** compare. **Keep on the board** saves it; closing
  without keeping it takes it off.
- You can also drag a pedal from a shelf to its place in the chain, or from the
  chain back to the shelves to remove it.
- Search by name or by kind. The star adds a pedal to your favorites, which all
  your projects share.

## L'atelier

**L'atelier**, next to **Add a pedal**, is where you make pedals. Start from an
empty box or from one of Boréal's pedals, and change its circuit while you play.

- Click a part to open it: its curve, its values, and the knob that turns it.
  **+** adds a part on the wire. Drag a part to move it.
- **Hear without** skips the part. **Ctrl+Z** and **Ctrl+Shift+Z** undo and
  redo.
- **Name and look** changes the name, the kind, the color and the knobs.
- **Put on the board** plugs the pedal into the chain. Up to eight pedals from
  L'atelier play at once. The project keeps a copy, so it sounds the same on
  another computer, even if the pedal later changes or disappears.

Pedals are saved as you go in the `atelier` folder, next to the
[settings file](#the-settings-file).

### The marketplace

The **Marketplace** tab shows the pedals that other players published, and
Boréal's. Search by name, by sound or by player.

- Click a pedal to play it right away. Its knobs turn and its circuit is open.
- **Add to my pedals** keeps it. Changing its circuit keeps it too. Turning its
  knobs does not.
- Its sheet says who made it, what it comes from, and what you may do with your
  own version.

### Publishing a pedal

**Publish**, under **Name and look**, sends the pedal to the marketplace. It
needs a name, a color and a sentence that says how it sounds. You also choose
what others may do with it. A copy keeps the rule of the pedal it comes from.

Boréal's server measures the pedal first and says what to correct, such as a
volume jump. Then someone at Boréal listens to it and answers within seven
days. The answer shows on the same page. While it waits, **Take it back**
cancels. You can send a new version later; the earlier one stays until the new
one is accepted. To remove a published pedal, use the website.

Publishing needs an account. It is made on the website, with no email address
and no password.

### Links to the website

Two optional links go to L'atelier on the website:

- **Your account**: type the code that "Add a device" gives you on the website,
  and the same pedals are in both places.
- **Website bench**: paste a bench's key, and the pedal changes here, on the
  website and for the AI assistant working on it, all at the same time.

Without a code or a key, nothing leaves your computer. The marketplace only
reads the list of pedals.

## The TN-1 tuner

The tuner is always on. The note shows in the top bar, with its octave and how
far off it is, and on the small TN-1 on the board. Green in the middle is in
tune, amber is close, red is far. A note shows once it is held for about one to
two tenths of a second, so some notes of a fast riff do not appear.

It always shows the real note, with `#` for accidentals: an E flat reads `D#`.
In the guitar and bass modes, it aims for the nearest string of the chosen
tuning.

To open the large TN-1, press **T**, or click the small one, the tuning fork or
the note display. Press **T** again, or click its rubber pad or beside it, to
close it.

- **MODE** goes through 12 modes: bass (♭3 to ♭0), guitar (♭6 to ♭0) and
  chromatic. The number of flats is how many semitones down the instrument is
  tuned. Guitars go up to 7 strings, basses up to 6.
- **STREAM/CENT** changes how the LEDs work. In CENT, one LED is 5 cents. In
  STREAM, they run until the note is in tune. Hold the button for 2 seconds for
  **high brightness**.
- **PITCH ▼ ▲** sets the reference A, from 432 to 446 Hz.
- **OUTPUT** and **BYPASS** are the two outputs; click a jack to move the cable
  there. With OUTPUT, the sound is muted while the TN-1 is open. With BYPASS,
  you still hear the guitar.

## CLAMP, the noise gate

CLAMP listens to your clean guitar. It turns the sound down at its place on the
board, and again on the amplified sound, where the noise is.

**THRESH** (−90 to −20 dB) is the level it compares the string to:

- well above it, the sound is left alone;
- near it, the highs go first;
- below it, everything goes down, further and further as the string dies out.

Set low, it only cleans up silences. Higher, it also cleans the stops inside a
riff. Raise it just enough for your stops to be clean; if a fading note is cut
short, bring it back down a little. For a very saturated sound, −42 dB is a good
start with a calibrated guitar.

**DECAY** (5 to 500 ms) is how long CLAMP takes to close. Short for tight palm
mutes, long for notes that ring. With a long DECAY, very short stops stay noisy.

CLAMP does not remove the hiss under a note that is still loud.

## The application

The application opens the same window as the plugin, L'atelier included, and
plays straight through your sound card. The first time, it asks where the guitar
is; no input is opened before you choose. The button at the top left reopens the
**Sound card** panel and shows the latency.

| Setting | |
|---|---|
| **Driver** | on Windows, **ASIO** has the shortest delay; WASAPI works with every card |
| **Guitar** | the input the guitar is plugged into; **Level** moves when you play |
| **Jacks** | which pair of inputs, if the card has more than two |
| **Output**, **Rate** | where and how the sound comes out |
| **Buffer** | smaller means less delay; if the sound breaks up, choose a larger one |

The application reopens with what you were playing when you closed it. If the
card is unplugged, the sound comes back when the card does.

## Settings

The gear opens the settings: input calibration, guitar input, reference A, the
level of 0 VU, window size (75, 100, 125 or 150%) and language (English or
French). Every change is saved at once. These settings describe your setup, not
your sound, so they are not part of the project.

## Calibration

Boréal brings your sound card's level to its own reference, where a hard pick
stroke peaks at −12 dBFS. The amps' gain depends on it.

1. Set the gain of your sound card so that it never clips.
2. Open the settings. The **Live input** bar should move when you play.
3. Click **Measure 5 s** and play your loudest passage.
4. Click **Apply** to keep the measured peak.

If Boréal shows "No clear signal", check the guitar input and try again.

### The settings file

| System | File |
|---|---|
| Windows | `%APPDATA%\Boreal\settings.toml` |
| macOS | `~/Library/Application Support/Boreal/settings.toml` |
| Linux | `~/.config/Boreal/settings.toml` |

You can edit it by hand while the plugin is closed:

```toml
# Peak of a hard pick stroke, in dBFS, as the sound card receives it
# (-40 to 0). Default: -12.
cal_dbfs = -12.0
```

Every instance of the plugin shares this file. It is read when an instance is
created and each time its window opens. If it is missing or cannot be read, a new
instance uses the default values.

## Rendering files with boreal-render

`boreal-render` puts WAV files through the same chain as the plugin, without a
host. Run it from the root of the repository:

```sh
# One dry recording with one set of settings (24-bit stereo WAV)
cargo run -p boreal-render --release -- render --input di.wav --settings crates/boreal-render/settings/crunch.toml --output out.wav

# Every recording in assets/di with every file in crates/boreal-render/settings
cargo run -p boreal-render --release -- render-all --out renders

# The tuner on a file: one line per half second
cargo run -p boreal-render --release -- tune --input assets/di/notes/E2.wav

# CPU use (computing time / audio length)
cargo run -p boreal-render --release -- bench --block 32 --seconds 20
```

The settings provided are `clean`, `crunch` and `metal` for FORGE, `rampart`,
`regent` and `sovereign`. `render-all` calibrates each file on its own peak.
With `render`, `--cal <dBFS>` replaces the `cal_dbfs` of the settings.
