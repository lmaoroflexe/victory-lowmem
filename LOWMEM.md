# VIctory on NVIDIA, low-memory fork

A fork of [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) for PCs with a 6 GB card
and 16 GB of RAM. It is based on the upstream source of late November 2026 and adds a number of
switches, most of them off unless you set them. Licence: GPL-3.0-or-later, as upstream (see `LICENSE`).

**Read this first:**

- This fork does **not** raise the average frame rate. On the test PC it is about the same as the
  code it started from. What improved is stutter, the freeze when the world loads, crashes from a
  full card, and controls.
- Everything was measured on **one PC** (see "Test PC"), mostly in short sessions. Treat the numbers
  as one data point.
- No game files are included and none may be added. You need your own copy of the title. The
  patches that touch the title's code compare its bytes first and only fit build `1.0.2.1`.
- Upstream moves fast. Newer upstream releases have their own fixes for full cards; on the test PC
  (16 GB) they ran out of memory, which is why this fork stayed on the older base.

## Build

Same as upstream (see `README.md`):

```
cargo build --release -p victory
```

## Use

`Play-lowmem.cmd`, `Play-lowmem-compatibility.cmd` and `Play-lowmem-lower-graphics.cmd` in this folder are examples;
`Play-lowmem.cmd` is the default, the set that played best on the test PC; `Play-lowmem-compatibility.cmd` has the memory settings alone. Set
`VICTORY_GAME_DIR` to the folder with your copy of the title, or edit the path in the file. Every
switch below is passed as `--set NAME=VALUE`.

## What this fork adds

### Kept on in the example launcher (measured or judged useful on the test PC)

| Switch | What it does | Result on the test PC |
|---|---|---|
| `VICTORY_POOL_SMALL=1` | Small textures take 4 KB steps in memory blocks of their own, not 64 KB each | Textures waiting for room when walking: about 10,000 -> about 2,900; card under its budget; time inside frames longer than 1 s in a five-minute drive: 76-114 s -> 9 s |
| `VICTORY_BLOCK_ROOM_MB=192` | Of the empty space inside texture blocks only this much counts as room for new textures | Card stays at its budget after teleports and long play (5,087 MB against 5,213 MB over budget); ended a crash from a full card |
| `VICTORY_PIPELINE_WAIT_MS=25`, `VICTORY_PIPELINE_LOWEST=0` | A frame waits 25 ms at most for a shader that is still compiling; compile threads run at a higher priority | Not measurable in a scripted run; aimed at hitches when new effects appear |
| `VICTORY_SLOT_EVICT=0` | Turns off a once-a-second scan that freed nothing in this title | 13.8 against 12.4 fps with it on (one run each, within noise) |
| `VICTORY_PREFETCH_COLD=0` | Turns off this fork's fetching of swapped-out memory in one go before a copy | The prefetch showed no gain in its one test (more hitches), so the launcher keeps it off |
| `VICTORY_TRIM=1`, `VICTORY_TRIM_MB=1200` | Memory the title does not touch is handed back to Windows when free RAM falls below the line, not while pipelines are being made | Free RAM 2.9 -> 6.9 GB when it fires. With the default line (about 3 GB) it fired too often; 1200 was better |

Always on in this fork's code:

- DLSS is prepared at boot instead of in the first world frame (`VICTORY_DLSS_WARM=0` turns it off), and the texture unpacker keeps its buffers between requests (`VICTORY_DSTORAGE_BUFFERS=0` turns it off). Together: no 10-55 s freeze when the world loads.
- Textures are packed into the fullest memory block; the search for textures to release is capped at 4 ms a look.
- The window is black, not white, while the title starts.
- A `frame times` line in the log every few seconds: frames, median, 95th and 99th percentile, longest, frames over 100 ms and 250 ms.

### Controls

- `VICTORY_MNK=1 VICTORY_MOUSE_CAPTURE=1` are upstream's mouse and keyboard. This fork adds a second
  binding file for driving: a file named like the first with `-vehicle` before the extension
  (`bindings-vehicle.ini`) is used while an external mod reports that the player is in a vehicle.
  Example files in GTA V style: `docs/lowmem/bindings-gta5.ini` and `docs/lowmem/bindings-gta5-vehicle.ini`
  (point `VICTORY_MNK_BINDINGS` at the first; the second must sit beside it under the `-vehicle` name).
- While an external mod menu holds the named event `Local\LeonidaModMenuOpen` set, the title gets
  an idle pad and no keys (`VICTORY_MOD_MENU_BLOCKS=0` turns this off). No mod menu is part of this
  repository.

### The title's own graphics settings

From other forks (see Credits): `VICTORY_LOW_SHADOWS`, `VICTORY_LOW_VOLUMETRIC`, `VICTORY_LOD_SCALE`,
`VICTORY_SMALL_CULL`, `VICTORY_VEHICLE_LOD_BIAS`, `VICTORY_VOLUMETRIC_QUALITY`, `VICTORY_TREE_QUALITY`,
`VICTORY_TREE_TESS`, `VICTORY_GRASS_SHADOWS`, `VICTORY_SHADOW_EXTRAS`, `VICTORY_TESS_LOW`.

New in this fork (`crates/victory-loader/src/engine_fields.rs`):

- `VICTORY_GAME_SETTINGS=<hex offset>=<value>,...` writes any field of the settings structure that
  the title's settings function (`+0x22434a0`, build `1.0.2.1`) hands to the renderer, before the
  title applies it. A value is a 32-bit integer (`3`, `0x10`), a float with `f` before it (`f0.25`),
  or one byte with `b` before it (`b0`).
- `VICTORY_GAME_SETTINGS_DUMP=1` logs the fields `0x40..0x218` as the title has them.

What the dump showed with the Series S profile (the title stores no names for these):

| Offset | Console value | Known as |
|---|---|---|
| `d4` | 1.0 | world detail scale (`clamp(x, 0, 1) * 950 + 50` metres) |
| `10c` | 1.0 | small-object cull threshold |
| `184` | 0.0 | vehicle detail bias |
| `b8` | 2 | deep-surface quality |
| `6c 7c a4 b0 118 15c 168 19c 214` | 2 | quality tiers, purpose unknown |
| `12c 130` | 3 | quality tiers, purpose unknown |
| `88 8c` | 4 | unknown |
| `110` | 5 | unknown |
| `204 208` | 1920, 1080 | a render size |
| `1ec 1f0` | 3840, 2160 | an output size |
| `210` | 30 | a frame rate |

**Status: unproven.** With all fifteen tier fields at 0 the title ran, including one 21-minute
session, and nothing was reported as looking broken, but no gain in frame rate could be separated
from other changes made the same day. A short world detail distance (`d4=f0.05`) made fast movement
stutter more. One session with the tier fields at 0 ended with the card lost (`0x887A0006`) while a
GPU overclock was active; which of the two caused it is not known. If you find out what a field
does, please share it.

### Tried and found to give nothing on the test PC

Kept in the source, off by default, listed so nobody has to repeat it:

| Idea | Result |
|---|---|
| `VICTORY_LEAVE_OUT=@file` with other forks' ray-tracing skip list | 13.3 against 13.6 fps; this base already leaves about 1,000 ray-tracing resolve programs out |
| Lowered graphics switches (shadows 1280, detail 0.35, cull 2, trees, fog, grass shadows) | 13.0 against 12.5 fps, card 37 against 38 ms, draws per frame not lower |
| Precompiled compute programs (device method `0x218`; `VICTORY_PRECOMPILED=0` turns it off) | Index of 25,333 programs built, no failed lookups; dropped draws and fps unchanged |
| `VICTORY_LEVELS_ON_DEMAND=1` with `VICTORY_TILES_SMALL_WHEN_FULL_MB` and `VICTORY_LEVELS_MAX_SIDE` | Three pairings against the default mode: no difference in fps, slow frames or textures waiting |
| `VICTORY_SUBMIT_FRAMES=2` and `3` | No gain |
| `VICTORY_FAULT_UNLOCKED=1` | No measurable difference in a walk |
| `VICTORY_THIN_THREADS` above 8, more threads in general | Not tested above 8; the card had work queued 91-93 % of the time, so the processor is not what the frame waits for |

Also in the source, untested: `VICTORY_TEXTURE_DUMP`, `VICTORY_TEXTURE_SWAP`, `VICTORY_TEXTURE_PAINT`
(dump textures by a content key and load replacements).

## What limits the frame rate

From this fork's logs on the test PC, in a busy place (about 105 ms a frame):

- The card has work queued 91-93 % of the time; the submitting thread stands waiting for it 32-46 ms a frame.
- Card time stays near 37 ms whether a frame has 1,700 or 3,500 draws, and does not change with
  resolution or the title's quality settings.
- Preparing a frame takes about 60 ms of processor time, 24-31 ms of it copying and comparing the
  title's memory.

## What helped most and costs nothing

Closing background programs before playing. Same build and settings, same place:

| | Programs open | Programs closed |
|---|---|---|
| Typical fps | 6.9 | 8.9 |
| Frames over 250 ms | 10.2 % | 4.0 % |
| Freezes over 1 s | 14 | 4 |
| Lowest free RAM | 30 MB | 399 MB |

On 16 GB the title's stutter follows free RAM. A page file on a fast drive helps too.

## Test PC

GeForce RTX 3050 6 GB, 16 GB DDR4 at 2400 MHz, 8-core / 16-thread processor at 3.5 GHz, NVMe
drive, Windows 11. Series S profile, DLSS ultra performance, FSR frame generation 2x.

More numbers: `docs/lowmem/results.md`.

## Known problems

- After several teleports, or long play, the card is full and surfaces stay black or blurry.
- Over a long session the frame gets slower (60-67 ms in the first ten minutes, 79-83 ms after half an hour in one 38-minute run).
- Frames over a quarter second (0.5-4 % of frames) come with the first use of new shader programs and with low free RAM.
- Device method `0x1c8` (graphics pipelines from precompiled code) is not implemented.
- Three texture decoder tests in `crates/victory-formats/src/bcpack.rs` (`oracle_parity_*`) are switched off: the fast decoder and the reference decoder give different index bits for some BC7 blocks. Not known whether it shows in the picture.

## Credits

- [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA): the port this is a fork of, and everything not listed here.
- Dathinel/victory-4gb: small levels when the card is full, the texture size cap, the ray-tracing skip list, several of the title's quality settings.
- ImTaneax/VIctory-RTX3050-4gb: `engine.rs`, `engine_more.rs`, `patch.rs`, precompiled programs.
- ToLIManl/VIctory-Hydra and HSgod/ps5-fpsunlocker-gta6: the title's shadow and volumetric settings, as credited in `engine.rs` and `engine_more.rs`.
- KyleS98/VIctory-Neo: the idea of handing untouched memory back to Windows.
- fxceless/victory-fork, ItsMK1 and the other authors credited in the source files they wrote.

If a credit is missing or wrong, please open an issue.
