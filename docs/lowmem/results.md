# Measurements of the low-memory fork

All on one PC: GeForce RTX 3050 6 GB, 16 GB DDR4 at 2400 MHz, 8-core / 16-thread processor at
3.5 GHz, NVMe drive, Windows 11. Series S profile, DLSS ultra performance, FSR frame generation 2x.
"fps" is the real frame rate, before frame generation.

Most rows are a single run. Two runs with the same settings differ by about 2-3 fps, so smaller
differences mean nothing. Runs from different saves or places must not be compared with each other;
each table says where it was measured.

## Small-texture packing and the block limit (five minutes at one house, standing then walking)

| Build | Textures waiting | Card memory at the end | Busiest view | Seconds with a frame over 1 s |
|---|---|---|---|---|
| Base code | about 10,000 | 5,193 MB, no room | 9.1 fps | - |
| Fullest-block packing only | 6,763 | 5,545 MB, over budget | 8.9 fps | 23 |
| + `VICTORY_POOL_SMALL=1` | 2,943 | 4,920 MB, room | 9.8 fps | 13 |

After five teleports (budget about 5,100 MB): without `VICTORY_BLOCK_ROOM_MB` the card ended at
5,213 MB with 19,087 textures waiting; with 192 at 5,087 MB with 13,887 waiting. Both leave
thousands of surfaces black after teleports; the limit only keeps the card from going over.

## Memory hand-back and lowered graphics (same save, two far teleports, one run each)

| Run | Lowered graphics | Draws per frame | Card time | fps (median) |
|---|---|---|---|---|
| Without either | off | 2,565 | 38.5 ms | 12.5 |
| Lowered graphics | on | 3,481 | 37.2 ms | 13.0 |
| Hand-back only | off | 3,373 | 40.4 ms | 11.8 |
| Both | on | 2,746 | 37.8 ms | 13.0 |

## Long session (38 minutes, nine teleports, hand-back and lowered graphics on)

No crash; 23 hand-backs; 30,209 frames, 188 of them over 250 ms (0.62 %).

| Minutes | Typical frame | Frames over 250 ms |
|---|---|---|
| 0-5 | 67 ms | 1.21 % (includes loading) |
| 5-10 | 60 ms | 0.10 % |
| 10-15 | 70 ms | 0.36 % |
| 15-20 | 79 ms | 0.79 % |
| 20-25 | 79 ms | 0.32 % |
| 25-30 | 73 ms | 1.34 % |
| 30-35 | 79 ms | 0.66 % |

## Stress test (12 vehicles, 20 people, riot and falling cars spawned by a mod)

| Build | Quiet | Chaos | After cleanup |
|---|---|---|---|
| Without hand-back and lowered graphics | 7.8 fps | 5.1 fps | 7.1 fps |
| With both | 8.1 fps | 5.7 fps | 8.9 fps |

Both survived and nothing was refused.

## Play sessions in a heavy place (4,000-7,000 draws a frame), normal play, not scripted

These are sessions of ordinary play from the same save, so the route differs from one to the next.

| Session | Settings | Minutes in the world | fps (median) | Frames over 250 ms | Freezes over 1 s |
|---|---|---|---|---|---|
| A | lowered graphics | 2 | 6.9 | 8.6 % | 3 |
| B | A + detail scale 0.05, cull 16, shadows 1024 | 4 | 8.1 | 8.8 % | 10 |
| C | B + fifteen tier fields at 0 (`VICTORY_GAME_SETTINGS`) | 2.5 | 5.6 | 11.2 % | 8 |
| D | tier fields at 0, detail scale 0.35, cull 2; background programs open | 5 | 6.9 | 10.2 % | 14 |
| E | as D; background programs closed | 5 | 8.9 | 4.0 % | 4 |
| F | as E | 3 | 9.1 | 2.3 % | 3 |
| G | as E | 21.5 | 8.1 | 2.1 % | 5 |
| H | as E | 5.5 | 7.8 | 3.5 % | 5 |
| I | as C; background programs closed | 2 | 9.4 | 1.7 % | 1 |

- D against E is the clearest result in this file: closing background programs.
- From session D on, the processor's C-states and SpeedStep were off in the firmware and the card
  was overclocked a little; D shows no gain from that against A.
- One further session with the settings of E ended after two minutes with the card lost
  (`0x887A0006`) and four display-driver errors in the Windows log in the same second. Sessions F to
  I ran after it without that.
- In session G the memory hand-back fired 19 times in 21.5 minutes, with about 1.1 GB free before
  most of them.

## Where the frame goes (busy place, 105 ms a frame, 9.5 fps)

| Part | Time |
|---|---|
| Preparing on the submitting thread | about 60 ms: 24-31 ms copying and comparing the title's memory, 9 ms asking what was written, 6 ms planning, the rest smaller steps |
| Waiting for the card inside that | 32-46 ms |
| Copying the card's results back (a thread of its own) | 11-25 ms for about 1 MB in 13 trips |
| List calls translated by eight threads | 35,794 a frame in 323 ms of thread time |
| The card with work queued | 91-93 % of the time |

A timing build in another busy place put the card at 62 ms a frame (an upper bound, the timing adds
to it): 3,994 indirect draws 31 ms, 1,307 compute dispatches 20 ms, mesh draws 4.5 ms, copies of
ours 3 ms, texture uploads 1.3 ms. No single kind of command took more than 3 ms.
