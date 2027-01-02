# Milestone 3 playtest: feel slice

The milestone 3 gate is your sign-off on how aiming and shooting feel. This is a grey-box Level 1 (Harbor Overlook, Timed mode: 4 targets, 2:00, 25 rounds) with capsule-style targets standing on boxes. There are no AI, civilians, audio, menus or art yet; those come in milestone 4 and 5.

![Unscoped](../screenshots/m3-desktop.png)
![Scoped, 8x, aimed at the nearest target](../screenshots/m3-desktop-scoped.png)

## Run it

- Desktop: `cargo run -p ow_app --release` (Linux also needs `libudev-dev` to build and `libxkbcommon-x11-0` at runtime).
- Web: `cd crates/ow_app && trunk serve --release`, then open the printed URL in Chrome or Edge with WebGPU.

## Controls

| Input | Action |
| --- | --- |
| Click | Capture the mouse (first click only captures; it does not fire) |
| Mouse | Aim (raw input, no acceleration) |
| Left click | Fire |
| Right click / Z | Scope in / out |
| Wheel, `+` / `-` | Magnification (2x, 4x, 8x, 12x, 16x, capped by the rifle) |
| Shift | Hold breath (drains over 4 s; exhaustion adds heavy sway for 3 s) |
| R | Reload |
| Arrow keys | Fine aim |
| Esc / P | Pause and release the mouse |
| F2 | Cycle mouse smoothing (Off / Low / High) |
| `[` / `]` | Sensitivity down / up |
| F3 | Cycle rifle (to compare drop, recoil and sway) |
| F5, or Enter on the summary | Restart |

## What to try

1. Turn quickly and slowly, unscoped and scoped. Does the view ever lag the mouse, stutter or jump?
2. Scope in at 8x and let the reticle drift. Is the sway readable and fair? Is holding breath clearly steadier?
3. Hold breath until exhaustion. Does the penalty feel right?
4. Fire at targets at different ranges. Does the bullet land where the mil-dots predict (1 mil = 1 m at 1,000 m)? Watch the wind readout.
5. Fire several rounds quickly. Does recoil kick and settle believably? Bolt and reload timing?
6. Switch rifles with F3 and compare.
7. Finish a run (win and lose). Score and summary correct? Restart clean?
8. Adjust sensitivity and smoothing; note the values you prefer.

## What to report

For anything that feels off: what you did, what you expected, what happened, and whether it was unscoped or scoped (with magnification). All tuning numbers live in `assets/data/feel.ron` and `rules.ron`, so most fixes are data changes.
