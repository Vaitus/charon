# entities' repose 🚣

![start-export](https://github.com/eerii/charon/assets/22449369/eb9023e2-9c4f-4b20-ae4c-f8129d1a5b5e)

**entities' repose** is a traffic management game where you are tasked with guiding spirits through the rivers of the underworld. you will need to build the way for them, but soon you will find that there are **too many entities**! comment bellow how many ghosts you managed to save (^-^)

<p float="left">
  <img src="https://github.com/eerii/charon/assets/22449369/e2575f22-9262-42aa-b787-e14fa93a1fdf" width="49%" />
  <img src="https://github.com/eerii/charon/assets/22449369/711ff13c-2056-481e-953f-db34f6695474" width="49%" />
</p>

## Local edition

This checkout builds on [eri's Bevy Jam #4 game](https://eerii.itch.io/charon). The link opens the original jam version. Run this checkout to play with the changes below.

- Hold the left mouse button or **E** and drag to draw. Start on an existing river to extend it or add a branch.
- Drag back along the same stroke to trim it. This refunds only tiles you just placed.
- Click a river tile to remove it, or drag with the right mouse button to erase several. Entrances and wells are protected.
- Press **Ctrl+Z** (**Cmd+Z** on macOS) to undo a stroke. The last 32 edits are available. Ghosts, timers and scores keep moving.
- A well turns pink when its queue is full. Ghosts can use a longer open route and will reconsider their path as you edit the river. Entrances cannot carry traffic from another entrance.
- After 1,000 souls, wells spawn every 600 souls and entrances every 300 souls after 1,500. River speed and well drain ramp smoothly up to 1.35×, and board expansions grant bonus tiles so you can build bypasses as the pace climbs.
- Entrances speed up down to 0.5 seconds per ghost. Continuous blockage loses after 20 seconds regardless of spawn speed, and the warning counts down the actual seconds left.
- Press **Esc** or the pause button to pause, and **Esc** again to resume with the same board and score. **End run** stops early and keeps your score. The game also pauses when its window loses focus.
- Press **M** or the speaker button to mute.
- Settings cover music and effects volume, your name, pausing on focus loss, control hints, text size, less flashing, and controls.
- The leaderboard keeps the ten best runs on your device, with name, score and time. There is no online leaderboard yet. The notes in [src/leaderboard.rs](src/leaderboard.rs) describe where to add one. Raise `RULES_VERSION` in [src/game.rs](src/game.rs) when a change affects scores.

### Run locally

From the repository directory, use stable Rust and Cargo. On Linux the build also needs a C toolchain, pkg-config, ALSA and udev development files, and X11 support.

```sh
cargo run --release --locked
cargo test --locked
```

To test the late game, press **.** to speed up (2x, 4x, 8x) and **,** to slow down again. This works in debug builds (`cargo run`), and in the web build with `?debug` added to the URL. Runs that were sped up don't count for the leaderboard or best score.

The game stores settings and high scores in `.data` under the working directory, or in localStorage in the browser. The original nightly linker settings are optional via `cargo +nightly run-fast` and require the platform tools listed in [.cargo/fast-build.toml](.cargo/fast-build.toml).

---

### submission for the [bevy jam](https://itch.io/jam/bevy-jam-4) #4

this is my second tiny game using bevy and I am even more in love with it now than the first time. i had an awesome time working on it, and despite being away for half of the jam and not being able to do everything, i am really happy with at least having finished something.

source code at: <https://github.com/eerii/charon>

---

### using

- [bevy](https://github.com/bevyengine/bevy) game engine v0.12 (MIT, Apache 2.0)

- [bevy_asset_loader](https://github.com/NiklasEi/bevy_asset_loader) and [bevy_embedded_assets](https://github.com/vleue/bevy_embedded_assets) for assets (MIT, Apache 2.0)

- [bevy_kira_audio](https://github.com/NiklasEi/bevy_kira_audio) for audio (MIT, Apache 2.0)

- [bevy_ecs_tilemap](https://github.com/StarArawn/bevy_ecs_tilemap) (0.12 branch) for the tile system (MIT, Apache 2.0)

- [bevy_persistent](https://github.com/umut-sahin/bevy-persistent) for saving options and scores (MIT, Apache 2.0)

- [iyes_progress](https://github.com/IyesGames/iyes_progress) for the loading screen count (MIT, Apache 2.0)

- my [project template](https://github.com/eerii/hello-bevy) with ci (MIT, Apache 2.0)

- [aseprite](https://www.aseprite.org/) and [procreate](https://procreate.com/) for drawing

- [audacity](https://github.com/audacity/audacity) to create music (an attempt was made, sorry for your ears)

<details>
    <summary>todo</summary>

- [x] base systems (finde) 0.1
    - [x] compile and test builds (web, local)
    - [x] tilemap basics
    - [x] draw tiles
    - [x] spawn entities
    - [x] basic pathfinding

- [x] improved core (jue, vie) 0.2
    - [x] improved pathfinding
    - [x] bouncy collisions
    - [x] autotile shapes

- [x] mvp gameplay loop (sab mañ) 0.3
    - [x] game score
    - [x] multiple start/end points
    - [x] spawn end points
    - [x] lose timer and visual feedback

- [x] important tweaks (dom) 0.4
    - [x] add sprites
    - [x] zoom out screen
    - [x] limited path tiles
    - [x] overlay ui

- [ ] new features (lun)
    - [x] end screen (win/lose)
    - [x] restart game
    - [x] main menu with image
    - [x] music 
    - [x] tutorial text
    - [x] fullscreen
    - [x] let the player know no tiles left
    - [x] initial text when less than 30 entities 
    - [x] sounds (ui, entities)

- [ ] playtesting and bugfixing (lun)
    - [x] review settings menu
    - [ ] profiling and optimization

- [ ] presentation (lun)
    - [x] write readme
    - [x] write jam page
    - [ ] submit game

- [ ] would be nice (???)
    - [x] animations
    - [ ] other river types + bridges
    - [ ] other spirit behaviour
    - [ ] better path drawing 
    - [ ] alternate paths
    - [ ] improve lose timer
    - [ ] spirit dialogues
    - [ ] tweening and animation
    - [ ] tiles only despawn after no entities are in them

</details>
