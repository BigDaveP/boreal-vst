# Assets: sources and licences

Every file under `assets/` is listed here, with its source, author, licence,
required attribution, the date the licence was checked on the author's own
page, and every transformation applied. Only CC0, CC BY or CC BY-SA files
(or files we made) go into this repository. No cabinet IR here is synthetic.

## Cabinet IRs (`assets/ir/`)

| File | Source (title as published) | Author | Licence | Attribution required | Checked | Transformations |
|---|---|---|---|---|---|---|
| `assets/ir/4x12-v30/4x12-v30-dyn57-even.wav` | <https://freesound.org/people/jesterdyne/sounds/616702/>, "Cabinet IR BG412S Even V30 SM57" | jesterdyne | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | None (CC0). Credited as a courtesy: "Cabinet IR by jesterdyne (Freesound), CC0 1.0". | 2026-12-21 | None. The original file was downloaded by the project's author from Freesound (login required) and committed unmodified: 48 kHz, 24-bit PCM, mono, 57 420 frames, 172 304 bytes, sha256 `6b05c813831d967c983be2632021ddeca38209625b4083c4709c3636c627008e`. Renamed only. At run time `Ir::prepared` cuts it to 170 ms and normalises it; the file itself is not changed. |

What the author's page says about the source: a real closed 4x12 cabinet
fitted with two V30 speakers, captured with a dynamic mic. This IR is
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
