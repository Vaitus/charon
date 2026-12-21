# What happens around 2,400 souls?

**Playtest faster expansion with earlier wells and a 650 ms minimum spawn interval.** Keep the 30-miss loss threshold. This preserves the need to fix individual jams while giving well-routed boards room to grow. The baseline for these measurements is commit 4b643bf.

## Why runs stall

The [level schedule](../src/game.rs#L19) adds a sixth well at 1,000, then no more until 3,000. During that gap four more entrances are scheduled at 1,200, 1,500, 2,000 and 2,500. Each well can [clear one soul every quarter second](../src/spirits.rs#L407). Six wells can clear at most 24 per second, even with perfect routes.

The 14 baseline runs that reached 2,400 all had demand above their total well capacity. Their median was 28.6 spawn attempts per second. The theoretical maximum of 34 assumes all 17 entrances have fully accelerated. Actual attempts include blocked spawns. A missed spawn adds a strike, and a successful spawn removes one. So excess demand makes queues likely, but does not guarantee a loss. A single entrance with poor access can lose even when other wells have capacity.

The [spawn timer](../src/spirits.rs#L122) drops from 1.2 s by 5 ms after each success until it reaches 0.5 s. A continuously blocked entrance with an empty counter therefore takes about 36 seconds to lose when fresh and 15 seconds at full speed. Its [warning number](../src/spirits.rs#L212) is calculated from strikes, so it only resembles seconds at the fastest speed, and changes to !!! with six strikes left. Show real time until loss under continuous blockage if the interval changes.

## What to try

- Keep the current milestones through 1,000. After that, add wells at 1,600, 2,200, 2,800, 3,400, 4,000 and 4,600. Each comes with the usual four tiles.
- Keep the entrance milestones through 1,500, then add an entrance every 300 souls through 4,800. Around 2,400, that gives roughly 14 seconds between entrances at the observed scoring pace. Each comes with the usual two tiles.
- Keep the acceleration step. Stop at 650 ms instead of 500 ms. At full speed that gives about 19.5 seconds to recover from a complete blockage starting at zero strikes.
- Watch for missed placements. The [spawn counters](../src/game.rs#L165) advance before the border search can fail. The experiment retains this behavior. If a scheduled well has no space, consider retrying it when the board expands.
- Test on a browser at both 30 and 60 frames per second before choosing final values. The simulation also uses per-frame velocity smoothing and collision impulses. The measured frame-rate difference merits a separate check.

## Results

Each row uses seeds 0–99 at 60 updates per second. Counts are runs reaching at least the score shown, including runs that end on the same frame. Runs stop at 5,000. These compare one building strategy across rules and do not estimate player win rates.

| Rules | 2,400 | 3,000 | 4,000 | 5,000 |
|---|---:|---:|---:|---:|
| Current | 14 | 0 | 0 | 0 |
| Faster entrance schedule alone | 14 | 0 | 0 | 0 |
| 45 strikes instead of 30 | 36 | 2 | 0 | 0 |
| About 20 seconds once connected | 18 | 0 | 0 | 0 |
| Earlier wells alone | 36 | 21 | 9 | 7 |
| 650 ms alone | 41 | 13 | 2 | 1 |
| Earlier wells and faster expansion at 500 ms | 35 | 16 | 4 | 0 |
| Earlier wells and 650 ms, original expansion | 59 | 49 | 38 | 37 |
| **Earlier wells and faster expansion at 650 ms** | **61** | **48** | **28** | **20** |
| Earlier wells and faster expansion at 700 ms | 66 | 57 | 43 | 33 |
| Earlier wells and faster expansion at 750 ms | 69 | 65 | 53 | 43 |

The two 650 ms variants with earlier wells are close at 3,000. More frequent entrances keep pressure on later, reducing runs that reach 5,000 from 37 to 20. The 650 ms choice is a design judgment for a hard game. A human playtest should check whether players can spot a jam, draw a bypass and see the warning recede before the next entrance appears.

| Sensitivity check | Current reaching 3,000 | Proposed reaching 3,000 |
|---|---:|---:|
| Immediate connections and bypasses, 60 Hz | 0 | 48 |
| Immediate connections only, 60 Hz | 0 | 6 |
| Immediate connections and bypasses, 30 Hz | 0 | 28 |

## Scope and reproduction

[Raw results](runs.csv) include milestones and final outcomes from 1,700 runs. The [simulation patch](simulation.patch) is for a disposable copy of game commit 4b643bf. It replaces the executable with a headless test runner. It uses the game's milestone placement, tile budget, pathfinding, reservations, spawning, collision, movement and scoring systems. It seeds placement and collision randomness separately. The runner checks the loss counter directly and omits rendering, UI and real input. It joins wells, then entrances, minimizing new tiles. Every two seconds it tries to bypass congestion at the most blocked entrance with at least five strikes, keeping three spare tiles. It never erases. This builder is fast but can make poor routing choices. Different schedules change later placements even with the same seed.

Run from the game repository root with the native Rust dependencies available. The commands create a separate temporary copy. This test used stable Rust 1.99.1 on Linux.

```sh
set -eu
root="$PWD"
work=$(mktemp -d)
git archive 4b643bf | tar -x -C "$work"
cd "$work"
git apply "$root/research/simulation.patch"
export CARGO_TARGET_DIR="$root/target"
cargo +stable build --release --locked
for mode in 500-b 650-b-some-fast; do
  "$CARGO_TARGET_DIR/release/charonprobe" 60 100 "$mode" > "$mode.csv"
done
```

The arguments are frame rate, number of seeds and mode. Mode starts with the minimum interval in milliseconds. Suffixes select bypass building (`b`), earlier wells (`some`), faster entrance milestones (`fast`), 45 strikes (`long`) or a time-weighted counter after first connection (`timed`). The CSV records each snapshot after scoring, before new milestones spawn on the next update. Group by frame rate, mode and seed and take the last row for final scores. The simulation only covers the first 5,000 souls.

For design context, [Dinosaur Polo Club's interview about Mini Motorways](https://www.gamedeveloper.com/audio/-i-mini-motorways-i-and-the-delicate-art-of-marrying-complexity-and-minimalism) describes balancing demand, available upgrades, map layout and movement together across player strategies. The numbers here come from this checkout.
