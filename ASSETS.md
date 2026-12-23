# Assets: sources and licences

Every file under `assets/` is listed here, with its source, author, licence,
required attribution, the date the licence was checked on the author's own
page, and every transformation applied. Only CC0 or CC BY files (or files
we made) go into this repository. No cabinet IR here is synthetic.

## Cabinet IRs (`assets/ir/`)

| File | Source | Author | Licence | Attribution required | Checked | Transformations |
|---|---|---|---|---|---|---|
| `assets/ir/4x12-v30/4x12-v30-dyn-even.wav` | <https://freesound.org/s/616702/>: impulse response of a closed 4x12 cabinet, dynamic mic, "Even" variant (described here instead of quoting the title, which names a microphone model) | jesterdyne | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | None (CC0). Credited as a courtesy: "Cabinet IR by jesterdyne (Freesound), CC0 1.0". | 2026-12-21 | None. The original file was downloaded by the project's author from Freesound (login required) and committed unmodified: 48 kHz, 24-bit PCM, mono, 57 420 frames, 172 304 bytes, sha256 `6b05c813831d967c983be2632021ddeca38209625b4083c4709c3636c627008e`. Renamed only. At run time `Ir::prepared` cuts it to 170 ms and normalises it; the file itself is not changed. |

What the author's page says about the source: a real closed 4x12 cabinet
fitted with 12-inch guitar speakers, captured with a dynamic mic. This IR is
embedded in the plugin as the default cabinet (`crates/boreal-dsp/src/cab/mod.rs`).

## DI guitar recordings (`assets/di/`)

### Single notes (`assets/di/notes/`), named by pitch

- **Source:** FreePats, "FSBS Electric Guitar Direct", version 2022-09-11.
  - Page: <https://freepats.zenvoid.org/ElectricGuitar/clean-electric-guitar.html> (section "FSBS Electric Guitar Direct").
  - Download: <https://github.com/freepats/electric-guitar-FSBS-direct/releases/download/2022-09-11/EGuitarFSBS-direct-SFZ+FLAC-20220911.7z> (77 076 723 bytes, sha256 `7ab2a4551bb8847342d6fd10cc56e0642fcaf43f3be8d665269c4dc9bfbbd599`).
- **Author:** the FreePats project (freepats@zenvoid.org).
- **Licence:** [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
  - The author's page reads: "Published under the terms of the Creative Commons CC0 1.0 public domain dedication".
  - The archive's `LICENSE.txt` is the CC0 1.0 legal code.
- **Attribution required:** none (CC0). Credited as a courtesy: "FreePats project, FSBS Electric Guitar Direct, CC0 1.0".
- **Checked:** 2026-12-21.
- **Recording:** an electric guitar sampled directly into an audio interface's instrument input. These are the raw direct recordings, the unprocessed variant with no amp or effects. Bridge pickup.

| File | Source sample in the archive | Source sha256 |
|---|---|---|
| `assets/di/notes/E2.wav` | `samples/bridge/E2_s1_soft_01.flac` | `b2d8ef5bd76bc81933f27bb4beb02e08b6b7b40a344f1c8418b3fa7a673b230d` |
| `assets/di/notes/A2.wav` | `samples/bridge/A2_s2_soft_01.flac` | `fa4470681d53a7b53606db141b4154a5b726692aacd86df26da24ec8cfe43ccf` |
| `assets/di/notes/D3.wav` | `samples/bridge/D3_s3_soft_01.flac` | `99c68248b9319ad528cfe24e2f68a6f75c95355220c70febc09e5945504dad76` |
| `assets/di/notes/G3.wav` | `samples/bridge/G3_s4_soft_01.flac` | `7668e3c84936bf26160686be145212df1ef5088d908f2d693f6bfca8edc7fdae` |
| `assets/di/notes/B3.wav` | `samples/bridge/B3_s5_soft_01.flac` | `a68911fe1e0bf2c306975e9c642d11b0874c81abe3274a472bcc22c0b2f43f3b` |
| `assets/di/notes/E4.wav` | `samples/bridge/E4_s6_soft_01.flac` | `0b96505db9a2501fc3fd451dec4eaf125d8e1400f20e69ece8bc51aba8970b65` |
| `assets/di/notes/C5.wav` | `samples/bridge/C5_s6_soft_01.flac` | `39fd710d5c5e00031506975894ca3946b422dbee6a12d516a389f5a323160e9b` |

**Transformations, the same for every note** (ffmpeg 6.1.1, `-map_metadata -1 -t 3.0 -af afade=t=out:st=2.95:d=0.05 -c:a pcm_s24le`):

1. Decoded from FLAC. The source is already 48 kHz, 24-bit, mono, so there was no resampling and no channel change.
2. Kept the first 3.0 s, from the start of the file, so the original pre-attack is kept. The samples run 9 to 38 s.
3. A 50 ms fade-out over the last 50 ms (2.95–3.0 s).
4. Written as 24-bit PCM WAV with no metadata, and renamed to the pitch.

The first 2.95 s are bit-identical to the source. No gain change was made: FreePats had already normalised each sample to a 0 dBFS peak.

**Why the soft takes:** each note has four hard takes and four soft ones. The hard plucks glide down in pitch after the attack, by 1 to 5 cents between 0.3 and 1.0 s; this is the string's tension modulation, which grows with amplitude. That is more than the 1-cent stability the tuner test asks of a recording. The soft plucks hold their pitch. Take `soft_01` was used for every note.

### Riffs (`assets/di/riffs/`)

None yet. No dry DI riff with a verified redistributable licence has been
obtained: the Freesound CC0 candidates need a logged-in download. Renders
use the single notes until riffs are added.

## Polices (`tools/art/fonts/`, `crates/boreal-gui/assets/gen/fonts/`)

All under the SIL Open Font License 1.1 (the licence text sits next to each
font of `tools/art/fonts/` as `OFL-*.txt`). They are used to draw the images:
labels are converted to outlines at export time, so no font is shipped inside
the images. Only four static Archivo instances, listed below, are loaded by the
plugin itself (egui).

### Archivo (interface text and image labels)

Source: <https://github.com/google/fonts>, folder `ofl/archivo/`, at commit
`ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9` (main on 2026-12-21). Copyright 2020
The Archivo Project Authors. Version 2.001, axes `wght` 100–900 and `wdth` 62–125.

| File here | Source file | sha256 |
|---|---|---|
| `tools/art/fonts/Archivo[wdth,wght].ttf` | `ofl/archivo/Archivo[wdth,wght].ttf` | `0e094a7d3c7c4c25cf1310c4b30014f1dae9332220b1c2c88f4fa996f0b05053` |
| `tools/art/fonts/Archivo-Italic[wdth,wght].ttf` | `ofl/archivo/Archivo-Italic[wdth,wght].ttf` | `305d13b4eb80e62f7d517f78d7c045250d977552a420f2dbed906f314e761305` |
| `tools/art/fonts/OFL-archivo.txt` | `ofl/archivo/OFL.txt` | `108b4e57c9c796d3d38d0428ca7ee39de47ad93187302718d9b2d8864b9b716b` |

Files as downloaded, unmodified (sha256 checked against that commit on
2026-12-21). Licence:
[SIL Open Font License 1.1](https://openfontlicense.org/), which asks for the
copyright and licence notice to stay with the font.

The static instances in `crates/boreal-gui/assets/gen/fonts/` are generated by
`cargo xtask art` (fontTools 4.69.1 `varLib.instancer`, every axis pinned,
nothing else changed). Four of them are compiled into the plugin
(`crates/boreal-gui/src/app.rs`); `Archivo-ExpandedBlack` is not, nothing uses
it yet. Each one keeps the copyright and licence notice in its name table; the
full text of the licence is in `tools/art/fonts/OFL-archivo.txt`:

| Generated file | Instance | In the plugin | sha256 |
|---|---|---|---|
| `Archivo-Regular.ttf` | `wght` 400, `wdth` 100 | yes | `a84ecd3bae75c2c8a78e665e3569b24795d18c2843c5cdab61b32c900653b850` |
| `Archivo-Medium.ttf` | `wght` 500, `wdth` 100 | yes | `6159b8e200c378434db37f64b1e2c1a23645f927ab90f395650badfe4b41b83a` |
| `Archivo-SemiBold.ttf` | `wght` 600, `wdth` 100 | yes | `5361db41990fcaea68dbd758bfe7d55fdad38cac4447d90dc76cade02e0e0931` |
| `Archivo-Bold.ttf` | `wght` 700, `wdth` 100 | yes | `564a1ef8b9d90eecc5abfcaebf1261c9ff18f9d136e9d3d08a2cd151eeeb1511` |
| `Archivo-ExpandedBlack.ttf` | `wght` 900, `wdth` 125 | no | `8ff8f3cf15c7aab8cf5a9ee974da59a2caaf035dff9a76ae067cfc0953327585` |

### Logo fonts (outlined, never shipped)

Used only by `tools/art/logo*.py` to draw the plate and the icon; the text is
converted to paths. Files as committed in `tools/art/fonts/`; the Google Fonts
commit they came from was not recorded.

| File | Copyright | sha256 |
|---|---|---|
| `Cinzel_wght_700.ttf` (+ `OFL-cinzel.txt`) | 2020 The Cinzel Project Authors | `2c6b1ff0d368efb73636700b69dbef707fa5602a06d085a4e91e5125082651f0` |
| `Limelight.ttf` (+ `OFL-limelight.txt`) | 2011 Sorkin Type Co | `c52d304129c1e0c8885a0302255bf449ab016abbb185dd913e4eab96c2332494` |
| `Mr_Dafoe.ttf` (+ `OFL-mrdafoe.txt`) | 2011 Alejandro Paul | `b4bf0768e8595fc599ff8d5dfb685e6842dd2f70b5166aa55f2d7adf5ee74f3e` |

## Generated images (`crates/boreal-gui/assets/gen/`)

Drawn by us (`tools/art/`), rasterised by `cargo xtask art`; never edited by
hand. CI regenerates them and fails if they differ from the committed files.

## Workshop images (`crates/boreal-gui/assets/atelier/`)

Drawn by us, with the same kit as the images above, for the workshop (L'atelier)
of Boréal's website, and copied here as WebP: the parts of a circuit, the bare
and painted cases, their lamps and knobs, and the faces of the pedals made of
blocks. GPL-3.0-or-later like the rest of the project.

`Archivo-Printed.ttf` is a subset of Archivo (`wght` 800, `wdth` 125) made from
the variable font listed above, for the names printed on the cases. Under the
same SIL Open Font License 1.1 (`tools/art/fonts/OFL-archivo.txt`). sha256
`e39a697bbe9184cef9b9f88eee60466b79c289499f52865ca5ec6b774eccac71`.
