# Overwatch: Sniper Operations — Rust Rebuild Spec

Nov 30, 2026 · @Bernard

Rebuild Overwatch as a native Rust game on the Bevy engine, keeping every mechanic of the browser prototype and expanding the campaign from 4 to 10 levels. The native build ships for Windows, macOS and Linux; a WebGPU/WASM build keeps the browser version alive from the same codebase.

## Overview

The browser prototype (`sniper-ops.html`, Three.js r160) proved the core loop: a fixed sniper nest, physically simulated bullets, a mil-dot scope, wind, AI targets among civilians, and a credit economy that buys better rifles. The rewrite keeps that loop and fixes what a single HTML file cannot do well: frame pacing, mouse input in sandboxed viewers, real asset pipelines, and deterministic simulation for testing.

**Goals**

- Native performance: 144 fps at 1440p on a mid-range GPU (RTX 3060 / RX 6600 class), 60 fps at 1080p on integrated graphics in the Low preset.
- Raw, unsmoothed mouse input with OS-level cursor grab, so scoped aiming never stutters.
- A deterministic 120 Hz simulation: the same seed and inputs always produce the same mission, so ballistics and AI are unit-testable and replays are possible.
- Data-driven content: levels, weapons, upgrades and environments live in RON files, so a designer adds a level without touching Rust.
- Ten campaign levels across six environment themes, plus a free-play Shooting Range.

**Carried over unchanged from the prototype**

- Two modes: Timed Operation and Kill Count Contract, with the same win and fail rules.
- Projectile ballistics with gravity, drag, a wind vector, 100 m zero, and the bullet cam on long headshots.
- Scope with 2x to 16x magnification, first-focal-plane mil-dots, rangefinder, wind readout, breath hold with a 4-second lung meter.
- Hostile AI states (guard, patrol, alert to cover or strafe for 10 s), civilians who panic, line-of-sight-aware spawning, and the spotter call-out.
- Four rifles, five upgrades, credits, unlocks and best scores.

**Non-goals for 1.0**

- Multiplayer, a free-roaming player, vehicles, destructible buildings, console ports and mod tooling beyond the RON data files.

## Technology stack

Build on Bevy 0.20, released October 8, 2026 ([release notes](https://bevy.org/news/bevy-0-20/)), pinned for the whole 1.0 cycle; upgrade only between milestones. Bevy gives an ECS, a PBR renderer with bloom and tone mapping, glTF skinned animation, a UI toolkit, and WebGPU/WASM output from one codebase. No general rigid-body physics engine is needed: bullets and line-of-sight are ray and segment casts against static geometry, handled by `parry3d` queries over a prebuilt BVH.

| Concern | Choice | Why |
| --- | --- | --- |
| Engine, ECS, renderer | `bevy` 0.20 | PBR, HDR + bloom, glTF animation, states, fixed-timestep schedules, WebGPU target |
| Collision queries | `parry3d` (f32) with a static BVH | Exact segment-vs-AABB / sphere / capsule casts; no dynamics needed |
| Audio | `bevy_kira_audio` (Kira backend) | Sample playback with tweens, spatial sends, mixer tracks, low latency |
| Procedural audio | `fundsp` rendered into Kira static buffers at startup | Rifle crack, bolt clacks, wind loop, heartbeat synthesized as in the prototype |
| Raw mouse | `bevy::input::mouse::AccumulatedMouseMotion` + `CursorGrabMode::Locked` | Unaccelerated OS deltas, no browser pointer-lock limits |
| Gamepad (optional) | Bevy `gilrs` backend | Stick aim with scoped-sensitivity curve |
| Data files | `serde` + `ron` | Levels, weapons, upgrades, environments as editable text |
| Save data | `serde_json` to the platform config dir via `directories` | Human-readable, versioned saves |
| RNG | `rand_chacha` (`ChaCha8Rng`) seeded per mission | Deterministic city layout, spawns, wind |
| Debug UI | `bevy_egui` behind the `dev` feature | Ballistics overlay, AI state inspector, level tuning |
| Profiling | `tracing` + Tracy via `bevy/trace_tracy` | Frame-time budgets per system |
| Asset baking | Custom `xtask` binary (KTX2/UASTC textures, glTF optimisation) | Small, fast-loading assets; UASTC is Bevy's recommended cross-platform format including WebGPU |

**Targets**

- Windows 10+ (DX12 / Vulkan), macOS 13+ (Metal), Linux (Vulkan, X11 and Wayland).
- Web: `wasm32-unknown-unknown` + WebGPU, built with `trunk`. WebGL2 is not supported; mesh shaders and the Solari path tracer stay off on web.
- Rust stable, edition 2024, MSRV = whatever Bevy 0.20 requires; CI pins the toolchain in `rust-toolchain.toml`.

**Build profiles**

- `dev`: opt-level 1 for the game crate, 3 for dependencies, dynamic linking, `dev` feature (egui, gizmos, hot-reload of RON).
- `release`: LTO thin, codegen-units 1, `panic = "abort"`, strip symbols.
- `web-release`: `opt-level = "z"`, `wasm-opt -O3`, Brotli-compressed assets.

## Architecture

The game is a set of Bevy plugins over one ECS world. Input and the camera run once per rendered frame; everything that decides an outcome (wind, AI, bullets, hits, mission rules) runs in `FixedUpdate` at 120 Hz on a time scale the bullet cam can slow. Rendering never feeds back into the simulation.

&#91;embedded content: frame schedule · 4 stages, 7 game states\]

The highlighted column is the deterministic core: given the same seed and input log it always produces the same mission.

| Plugin | Owns | Schedule |
| --- | --- | --- |
| `InputPlugin` | Cursor grab, raw deltas, bindings, smoothing | `PreUpdate` |
| `AimPlugin` | Yaw/pitch, sway, breath, recoil, zoom, camera transform | `Update` → `PostUpdate` |
| `BallisticsPlugin` | `Projectile` entities, integration, segment casts, hit events | `FixedUpdate` |
| `WindPlugin` | `WindField` resource (uniform or zoned), gusts | `FixedUpdate` |
| `AiPlugin` | Hostile and civilian state machines, alerts, spotters | `FixedUpdate` |
| `MissionPlugin` | Mode rules, timers, quotas, reinforcements, win/fail events | `FixedUpdate` |
| `CharacterPlugin` | Rig spawning, animation graphs, hitbox refresh | `Update` |
| `WorldPlugin` | Level generation, materials, lighting, BVH, despawn on exit | `OnEnter` / `OnExit` |
| `FxPlugin` | Particles, tracers, muzzle flash, bullet cam camera | `Update` |
| `AudioPlugin` | Kira tracks, synthesized buffers, emitters | `Update` |
| `UiPlugin` | HUD, scope reticle, menus, armory, settings | `Update` |
| `SavePlugin` | Profile and settings load, migrate, write | `Startup` / events |

**Rules**

- Game flow is a Bevy `States` enum (`Boot`, `Menu`, `Briefing`, `Playing`, `Paused`, `BulletCam`, `Summary`); every level entity carries `StateScoped(Playing)` so leaving a mission despawns it and frees GPU memory.
- `Time<Fixed>` is set to 120 Hz; `Time<Virtual>` relative speed carries the bullet cam's slow motion; frame time is clamped to 100 ms and at most 16 fixed steps run per frame.
- Systems talk through events (`ShotFired`, `ProjectileHit`, `TargetKilled`, `CivilianHit`, `AlertRaised`, `MissionEnded`), never by reaching into another plugin's components.

## Ballistics & weapons

Bullets are simulated projectiles stepped at 120 Hz in `FixedUpdate`, never hitscan. Each step integrates gravity, drag and wind, then casts the segment from the previous position against static colliders, hostile and civilian hitboxes, and the ground plane; the nearest hit wins.

**Integration per step (dt = 1/120 s)**

```latex
\begin{aligned}
v_y &\leftarrow v_y - g\,\Delta t \\
v_{xz} &\leftarrow v_{xz} + k_w\,\mathbf{w}_{xz}\,\Delta t \\
\mathbf{v} &\leftarrow \mathbf{v}\,(1 - c_d\,\Delta t) \\
\mathbf{p} &\leftarrow \mathbf{p} + \mathbf{v}\,\Delta t
\end{aligned}
```

Here g = 9.81 m/s², w is the live wind vector, k\_w is the weapon's wind sensitivity and c\_d its drag coefficient. Use `f32` for rendering but `f64` for the projectile state so a 1,200 m flight stays reproducible across platforms.

**Rules**

- Zeroing: at weapon load, iterate five times to find the bore elevation that puts the bullet on the line of sight at 100 m with no wind; store it as `ZeroAngle`.
- Drop table: after zeroing, simulate one flat shot and record holdover in mils every 10 m to 1,200 m (`DropTable`). The Ballistic Computer upgrade reads it for the lased range.
- Hip fire adds a random cone of 7 mrad half-angle; scoped fire adds none.
- Sway: two summed sine pairs (0.83, 1.97, 3.1 Hz yaw; 1.21, 0.57, 1.5 Hz pitch) scaled by 1.7 mrad scoped, 0.7 mrad unscoped, times the weapon's sway factor. Holding breath scales sway to 6 %; exhaustion scales it to 240 % for 3 s.
- Breath: lungs drain over 4 s while Shift is held (or toggled); refill over 3.5 s, or 6 s after exhaustion.
- Near-miss: any segment passing within 4 m of a hostile head (2 m when suppressed) alerts that hostile; within 6 m of a civilian head, the civilian panics.
- Impact: dust or blood particles scaled by distance; hostiles within 10 m of an impact (6 m suppressed) go to Alert.
- Bullet cam: on fire, pre-simulate the shot against current positions. If the first hit is a hostile head at 100 m or more, enter BulletCam: time scale = clamp(flight\_time / 2.2, 0.05, 0.4), dropping to 0.035 inside 14 m of the target, then a 1.8 s orbit of the impact. Click or Space skips.

**Weapons (RON: `assets/data/weapons.ron`)**

| Weapon | Type | Price (credits) | Muzzle velocity (m/s) | Drag c\_d | Wind k\_w | Mag | Cycle (s) | Max optic | Armor |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| M24 SWS | Bolt-action | 0 | 790 | 0.13 | 0.66 | 5 | 1.10 | 12x | 2 body hits |
| SR-25 DMR | Semi-auto | 3,500 | 780 | 0.14 | 0.70 | 10 | 0.32 | 8x | 2 body hits |
| AWM .338 | Bolt-action | 8,000 | 915 | 0.085 | 0.48 | 5 | 1.20 | 16x | 1 body hit |
| M82A1 .50 | Semi-auto | 15,000 | 860 | 0.07 | 0.36 | 10 | 0.55 | 16x | 1 body hit, passes thin cover |
| Mk 22 ASR (new) | Bolt-action, multi-caliber | 11,000 | 880 | 0.09 | 0.50 | 7 | 1.00 | 16x | 1 body hit |
| Suppressed VSS-style (new) | Semi-auto, subsonic | 6,500 | 300 | 0.20 | 1.40 | 20 | 0.18 | 6x | 2 body hits; near-misses never alert |

The two new rifles open new play styles: the Mk 22 is the late-game all-rounder, and the subsonic rifle is a short-range stealth tool with steep drop for the new close-quarters levels.

**Upgrades** (apply to every rifle): Bipod 2,000 (sway −35 %), Suppressor 2,500 (velocity −4 %, quieter, smaller alert radius), Extended Mag 1,800 (+2 bolt / +5 semi, +20 % ammo), Night Vision 4,500 (N while scoped), Ballistic Computer 6,000 (holdover marker), and new: Thermal Optic 9,000 (H toggles it while scoped, white-hot people through fog and smoke) and Wind Meter 3,000 (shows the wind at the target, not at the nest).

## AI, characters & animation

Every person is an entity with a `Humanoid` component, a skinned glTF rig, an `AnimationGraph` blending Idle, Walk, Run, Crouch, Aim and Death, and logical hitboxes that follow the animated head bone. AI runs in `FixedUpdate`; animation runs in `Update` on scaled time so slow motion slows everyone.

**Assets**

- Licence characters rather than reuse the prototype's three.js sample rigs. Target: 4 hostile body variants (light, plate-armored, ghillie, tactical with helmet) and 8 civilian variants, Mixamo-compatible skeletons, 15–25k triangles, 2k PBR textures, 3 LODs.
- Animation set per rig: idle, walk, run, crouch-idle, crouch-walk, aim-rifle, look-around, panic-run, and two death falls. Root motion off; the AI drives position.
- Hostiles carry a real weapon mesh attached to the right-hand bone and a red identification element (vest panel or armband) required by the rules.

**Hitboxes**

- Head: sphere, radius 0.15 m, centred between `Head` and `HeadTop_End` bones, refreshed each frame after animation.
- Body: capsule from pelvis to neck, radius 0.24 m. Limbs count as body hits.
- Armor: plate-armored hostiles take 2 body hits (1 with the AWM, Mk 22 or M82). Headshots always kill.

**Hostile states**

| State | Behaviour | Exit |
| --- | --- | --- |
| Guard | Stands at a visible point and sweeps ±40° toward the nest | Alerted |
| Patrol | Walks between 2–3 waypoints that are all visible from the nest, pausing 1–3.5 s | Alerted |
| Alert: cover | Sprints to the far side of the nearest rooftop object, crouches, faces the nest | After 10 s, back to Guard or Patrol |
| Alert: strafe | Random direction and speed (1.5–4.2 m/s) every 0.4–1.2 s, clamped to the spot | After 10 s |
| Spotting (new, Level 5+) | A hostile with binoculars scans; if he faces the nest for 3 s continuously, every hostile goes to Alert and the timer loses 15 s | Killed, or 3 s pass |
| Fleeing (new, VIP levels) | The VIP runs a fixed escape route to a vehicle | Reaches vehicle = mission failed |
| Dead | Ragdoll-lite: blended fall over 0.6 s in the bullet's direction | — |

**Civilians** walk sidewalks between random points at 1.0–1.5 m/s; within 18 m of an impact, or after any kill within 30 m, they panic and run at 4.6 m/s for 8 s. Night and crowd levels raise density, and some civilians cross the street, so a shot can pass through a crowd.

**Spawning and visibility**

- Every spawn spot is surveyed once at load: sample a 3 × 3 grid on roofs or 5 points on balconies, crane jibs and container tops, and keep the points where both head (1.6 m) and chest (1.2 m) are visible from the nest.
- Hostiles spawn and patrol only on visible points. Reinforcements enter from rooftop stair huts and walk into view.
- Spotter (T): call-out of the hostile nearest the crosshair, giving bearing, range and position type, plus a 4-second on-screen marker. It fires automatically after 25 s without a kill.

## World generation & rendering

Each level is generated from a seed plus a hand-tuned RON layout: the generator fills the target zone with blocks, then the layout file pins the nest, landmark structures and scripted spots. Same seed, same city, every run.

**Generator pipeline**

1. Read `LevelDef` (range band, nest height, theme, density, landmarks).
2. Lay rows of blocks from `range.min − 12 m` to `range.max + 40 m`, separated by streets; zone half-width = `range.min × 0.5 + 60 m`.
3. Fill each block with a building, a container lot, a crane, a plaza or a park by theme weights; landmarks from the RON layout override the fill.
4. Merge building walls into one mesh per facade style with world-scaled UVs (8 × 8 cells per tile = 25.6 m × 28.8 m); roofs, trims and parapets into shared meshes.
5. Instance repeated detail: windows' interior cards, AC units, water tanks, crates, cars, streetlights, trees, antennas.
6. Build the static collision BVH from every solid; tag thin cover (parapets, AC units, railings, crates, car bodies) so the M82 passes through it.
7. Survey spawn spots for line of sight; drop spots with no visible points.

**Assets and materials**

- Replace the prototype's canvas facades with authored trim sheets: 6 facade families (brick, concrete, glass curtain wall, stucco, metal cladding, panel), each with albedo, normal, ORM and an emissive interior mask; KTX2/UASTC.
- Parallax-mapped interior cards behind windows (one shader, 16 room variants) so lit windows show depth at 16x zoom.
- Modular props: cars (6 models), cranes (tower and gantry), shipping containers (4 sizes), streetlights (2), trees (4), rooftop kit (AC, vents, tanks, antennas, solar panels).

**Lighting and post per environment**

| Environment | Sky | Key light | Extras | Post |
| --- | --- | --- | --- | --- |
| Day | Bevy `Atmosphere`, sun 36° | Sun with cascaded shadows (4 cascades, 600 m) | HDR environment map for reflections | Bloom 0.15, ACES/AgX |
| Dusk | Atmosphere, sun 3.5° | Low orange sun, long shadows | Lit windows 16 %, lamps on | Bloom 0.3, warm grade |
| Fog | Overcast dome | Soft sun 0.9 lux scale | Volumetric fog, density 0.0024 | Bloom 0.15 |
| Night | Star dome + moon | Moonlight with shadows | 14 shadowless sodium spot lights near the zone, a work light that follows each hostile, lit windows 42 % | Bloom 0.5, NV and thermal passes |
| Rain (new) | Overcast, lightning flashes | Dim sun | GPU rain particles, wet-road reflections (SSR), puddle decals | Lens droplets on the scope |
| Snow (new) | Atmosphere, low sun | Bright sun, high albedo | Falling snow, snow-capped roof mesh variant, breath vapour | Bloom 0.2, cold grade |

**Performance budgets (High preset, 1440p, mid-range GPU)**

- Under 6.9 ms per frame (144 fps): opaque under 3 ms, shadows under 1.5 ms, post under 1 ms.
- Under 2,500 draw calls after instancing and merging; under 3 M visible triangles.
- Dynamic resolution between 60 % and 100 % when frame time exceeds budget for 1.2 s; never touch the HUD or reticle resolution.
- The scope renders the main camera at the zoomed FOV, not a second render target, so zooming costs nothing extra.

## Input, camera, scope & UI

The prototype's biggest complaint was choppy aim, so input is read raw and applied once per rendered frame, before the camera transform is written. Mouse motion never passes through the fixed physics step.

**Mouse and camera**

- Grab with `CursorGrabMode::Locked` (`Confined` fallback on platforms that refuse lock) on the first click into the window; Esc releases it and pauses.
- Read `AccumulatedMouseMotion` each frame: yaw −= dx × sens × (fov / 70°), pitch likewise with optional invert. No smoothing by default; settings offer Off / Low (45/s) / High (18/s) exponential smoothing.
- Clamp yaw to ±100° from the nest's facing and pitch to −69° … +34°.
- Camera transform = aim + sway + recoil, written in `PostUpdate` before transform propagation, so the scope never lags the mouse by a frame.
- Keyboard fine aim (arrows) and gamepad right stick use the same path with a response curve.

**Scope**

- Magnifications 2x, 4x, 8x, 12x, 16x (the weapon caps the maximum). Scoped vertical FOV = 2 × atan(tan(35°) / (mag × 2.2)).
- Reticle drawn as a Bevy UI node with a custom `UiMaterial` shader: mil-dots placed in true milliradians for the current FOV (first focal plane), posts, hash marks, illumination at night, NV and thermal colouring.
- Circular vignette with chromatic edge, scope shadow that shifts with sway, and parallax blur when the eye is off-axis.
- Readouts: lased range (m), magnification, wind arrow relative to view, crosswind and head/tail-wind components, breath meter, holdover (Ballistic Computer), NV/thermal state.

**HUD**: operation name and mode, objective (timer or kills remaining), wind panel, ammo with round pips and action state, breath meter, civilian casualty counter, toasts, hit-marker (white body, red head, amber armor), spotter marker, "Hold Shift to steady" prompt.

**Menus** (Bevy UI + Feathers widgets, rendered over a live slow pan of the selected level):

- Campaign: mode toggle, level cards with art, range, wind forecast, pay multiplier, best score/time and lock state; briefing panel; Deploy button showing the loadout.
- Armory: weapon list, rotating 3D preview in a dedicated render layer, stat bars, buy/equip, upgrades grid.
- Settings: hip and scoped sensitivity, smoothing, invert Y, FOV, volume per bus, breath hold/toggle, graphics preset (Low / Medium / High / Ultra), dynamic resolution on/off, key rebinding.
- Pause, mission summary (accuracy, headshots, longest shot, time, kills, civilians, score breakdown, credits earned), and a loading screen with tips.

## Audio

Keep the prototype's synthesized sounds as a fallback and a sound-design starting point, but ship recorded and layered samples for the rifles. Kira runs four mixer tracks (Weapons, World, UI, Music) with a shared convolution-style reverb send and a delay-based distance echo.

| Sound | Source | Behaviour |
| --- | --- | --- |
| Rifle report | 3 layers per weapon: mechanical click, muzzle blast, tail; pitch ±3 % per shot | Tail and echo length set by environment (urban long, fog damped, snow dry); suppressor swaps blast and tail for a subsonic thump |
| Supersonic crack and impact | Synthesized crack + impact samples by material (concrete, metal, glass, flesh) | Impact plays after distance / 343 s, so a 500 m hit lands about 1.5 s later |
| Bolt / charging handle | Recorded per weapon, 4 segments | Timed to the viewmodel animation events, not a fixed delay |
| Breath and heartbeat | fundsp synthesis | Heartbeat rate rises as lungs empty; gasp on exhaustion |
| Wind | Looping noise through a band-pass | Gain and centre frequency follow wind speed every 300 ms |
| Ambience | Per environment: harbour gulls and water, city traffic, industrial machinery, night dogs and distant sirens, rain bed, snow hush | 3D emitters placed by the generator |
| Hit-markers | Synthesized chimes | Distinct for body, head and armor |
| Music | Stems that fade in on Alert and on the final target | Ducks under the bullet cam whoosh |

## Campaign & levels

The campaign grows from 4 to 10 operations. Levels 1–4 keep their prototype tuning; Levels 5–10 each add one new mechanic, so the player learns one thing at a time, and the engagement band climbs from 80 m to 1,000 m. Every level supports both Timed and Kill Count modes unless the table says otherwise.

| # | Operation | Environment | Range (m) | Nest height (m) | Wind (m/s) | Timed: targets / time / rounds | Contract: quota / rounds | Civilians / limit | New mechanic | Pay |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Harbor Overlook | Day | 80–150 | 24 | 1–3 steady | 4 / 2:00 / 25 | 8 / 20 | 9 / 2 | Basics: drop, lead-free targets | ×1.0 |
| 2 | Downtown Dusk | Dusk | 150–280 | 42 | 3–6 crosswind | 5 / 2:30 / 25 | 10 / 23 | 12 / 2 | Half-cover, balconies | ×1.3 |
| 3 | Industrial Fog | Fog | 280–420 | 58 | 4–9 shifting | 5 / 3:00 / 27 | 10 / 25 | 8 / 2 | Heavy drop, cranes | ×1.6 |
| 4 | Midnight Blackout | Night | 400–550 | 72 | 6–12 erratic | 6 / 3:30 / 35 | 12 / 31 | 18 / 1 | Armor, night lighting | ×2.2 |
| 5 | Refinery Mirage (new) | Desert day | 300–480 | 46 | 2–7 gusting | 6 / 3:00 / 30 | 12 / 28 | 6 / 2 | Heat mirage + spotters | ×2.4 |
| 6 | Monsoon Crossing (new) | Rain | 200–380 | 38 | 5–10 squalls | 6 RPG teams / convoy clock / 30 | Timed only | 14 / 1 | Escort: fuse timers | ×2.6 |
| 7 | Alpine Checkpoint (new) | Snow | 550–750 | 310 above target | 4–11 valley | 6 / 3:30 / 30 | 12 / 30 | 4 / 1 | Steep-angle shots, moving trucks | ×3.0 |
| 8 | Embassy Siege (new) | Night, rain | 60–140 | 30 | 1–4 | 7 / 2:30 / 25 | Timed only | 10 hostages / 1 | Targets behind windows, hostages | ×3.0 |
| 9 | Dawn Extraction (new) | Dawn | 450–650 | 54 | 3–8 rising | 1 HVT among 3 decoys + 4 guards / 0:45 window / 15 | Timed only | 8 / 1 | Identify and lead a walking target | ×3.4 |
| 10 | Skyline Endgame (new) | Night storm | 700–1,000 | 120 | 6–14, three wind zones | 8 + HVT / 4:00 / 40 | 16 / 40 | 12 / 1 | Wind that changes along the path | ×4.0 |

**New level details**

- **5 · Refinery Mirage.** A desert refinery of pipe racks, flare stacks and storage tanks. Heat shimmer distorts the scoped image (a screen-space refraction pass whose strength grows with range and time of day), so the target's apparent position wobbles ±0.3 mil and the player learns to fire on the average. Introduces the Spotting hostile, who carries binoculars and raises the alarm if he watches the nest for 3 s. Dust gusts briefly cut visibility to 250 m. Targets stand on flare-stack platforms and tank roofs.
- **6 · Monsoon Crossing.** Overwatch for a friendly convoy crossing a river bridge in a downpour. Six RPG teams take positions on rooftops along the route; each starts a visible 25 s fuse once set, and any team that fires destroys a vehicle (three losses = fail). Rain hides tracers, wet roads reflect lights, lightning briefly lights the whole zone. Teaches target priority under time pressure.
- **7 · Alpine Checkpoint.** The nest is on a ridge 310 m above a border checkpoint, so every shot is steeply downhill. The game applies the rifleman's rule: drop depends on horizontal distance, so the lased slant range over-estimates holdover; the Ballistic Computer shows the corrected value. Thin air lowers drag by 15 %. Trucks drive the switchback road at 20–35 km/h, so the player leads moving targets (the rangefinder shows target speed with the Wind Meter upgrade). Falling snow and breath vapour on the scope.
- **8 · Embassy Siege.** Close range at night in rain: hostiles move between rooms of a lit embassy, visible only through windows and briefly on balconies. Ten hostages share the rooms; a single hostage hit fails the mission. Glass deflects a bullet up to 2° and slows it 10 %, so shots through angled windows need care. Each kill makes guards in the same room alert after 1.5 s. Rewards the subsonic rifle and suppressor.
- **9 · Dawn Extraction.** A port at sunrise. An HVT and three decoys in identical suits walk from cars to a helicopter over 45 s. Intel names one clue (briefcase hand, limp, red tie, or a guard who stays at the HVT's left), randomised per run. Shooting a decoy ends the window, as do the HVT reaching the helicopter or the window running out. The HVT walks at 1.4 m/s, so at 550 m with the M24 the lead is about 1 m.
- **10 · Skyline Endgame.** Rooftop to rooftop across a river at night in a storm, 700–1,000 m. Three wind flags sit at 250 m, 550 m and 850 m and show different speeds and directions; the bullet samples a `WindField` along its path, so the player reads all three. Phase 1: clear 8 guards from the helipad roofs. Phase 2: the HVT's helicopter lands and he has 30 s on the pad. Armor, spotters and civilians on lower roofs combine everything the campaign taught.

**Shooting Range (free play)**: steel plates at 100 m to 1,200 m, adjustable wind, gravity readouts, a ballistic trace overlay and weapon testing for any owned rifle. It pays no credits.

**Unlocks and ratings**: clearing a level in either mode unlocks the next. Each level awards up to 3 stars: clear it, finish with accuracy of 80 % or more, and meet a level challenge (for example, no alerts in Level 5, zero convoy losses in Level 6, or a headshot on a moving truck driver in Level 7). The Mk 22 unlocks for purchase after Level 6 and the Thermal Optic after Level 7.

## Progression, economy & save data

Credits come only from missions, so the armory paces the campaign: a player who clears each level once with average play can afford the AWM by Level 5 and the M82 or Mk 22 by Level 8.

**Scoring (per mission)**

- Kill: 100 + 75 for a headshot + 0.6 × distance in metres.
- Civilian or hostage casualty: −250.
- Win bonuses: time bonus 12 × seconds left (Timed), accuracy bonus 400 × hit ratio.
- Level 6 adds +150 per vehicle saved; Level 9 adds +500 for an HVT headshot.

**Credits**

- Win: score × level pay multiplier × 0.6, plus a first-clear bonus of 1,000 × level number per mode.
- Fail: 15 % of the positive kill score, so a failed attempt still moves the player forward.
- Each star earned for the first time: +500.

**Save file** (`saves/profile.json` in the platform data directory, written atomically through a temp file and rename):

```
{
  "version": 3,
  "unlocked": 5,
  "credits": 12450,
  "owned": ["m24", "sr25", "awm"],
  "equipped": "awm",
  "upgrades": ["bipod", "suppressor"],
  "best": { "3_timed": { "score": 4210, "time": 96 }, "3_kill": { "score": 5120 } },
  "stars": { "3": [true, true, false] },
  "cleared": ["1_timed", "2_timed", "3_kill"],
  "settings": { "sens": 1.0, "sens_scope": 0.85, "smooth": 0, "invert": false, "breath": "hold", "preset": "high", "fov": 70, "volumes": [0.8, 1.0, 0.7, 0.5] }
}
```

- A `version` field plus migration functions (`v1 → v2 → v3`) so old saves upgrade on load. An import tool reads the browser prototype's `overwatch_sniper_ops_v2` localStorage JSON, so web players keep their progress.
- Settings live in a separate `settings.json` so resetting progress never resets controls.

## Data formats, project layout, testing & milestones

All tunable numbers live in RON under `assets/data/`, hot-reloaded in dev builds; Rust code holds only behaviour. A level is one file.

**Example level definition** (`assets/data/levels/07_alpine_checkpoint.ron`)

```
LevelDef(
    id: 7,
    name: "Alpine Checkpoint",
    environment: "snow",
    seed: 0x7A1F_2C09,
    range: (550.0, 750.0),
    nest: (height: 310.0, facing_deg: 0.0, cover: SandbagsRock),
    wind: WindDef(min: 4.0, max: 11.0, gust: 2.8, shift: 0.6, erratic: false, zones: []),
    air_density_scale: 0.85,
    timed: (targets: 6, time_s: 210, rounds: 30),
    contract: Some((quota: 12, initial: 4, rounds: 30)),
    civilians: (count: 4, limit: 1),
    hostiles: (armored: true, spotters: 1, patrol_speed: 1.2, guard_ratio: 0.4),
    layout: "layouts/alpine_checkpoint.ron",
    vehicles: [ Route(path: "switchback", speed_kmh: (20.0, 35.0), interval_s: 18.0) ],
    challenge: HeadshotMovingDriver,
    pay: 3.0,
)
```

**Workspace layout**

```
overwatch/
├─ Cargo.toml            (workspace)
├─ crates/
│  ├─ ow_core/           sim types, ballistics, wind field, RNG — no Bevy, unit-tested
│  ├─ ow_game/           Bevy plugins: input, camera, scope, AI, spawning, mission, audio
│  ├─ ow_world/          city generator, materials, lighting presets, BVH build
│  ├─ ow_ui/             menus, HUD, armory, settings (Bevy UI + Feathers)
│  └─ ow_app/            binary: window, plugin wiring, platform glue
├─ xtask/                asset baking, packaging, save import
├─ assets/
│  ├─ data/              weapons.ron, upgrades.ron, environments.ron, levels/*.ron
│  ├─ models/ textures/ audio/ shaders/
└─ tests/                golden replays, ballistics tables
```

Keeping `ow_core` free of Bevy lets ballistics, wind and scoring run in plain `cargo test` in milliseconds.

**Testing**

- Ballistics golden tests: for every weapon, drop and drift at 100 m steps to 1,200 m must match the stored table within 1 mm, and the 100 m zero must hold within 0.5 mm.
- Determinism: a recorded input log replayed with the same seed must produce the same hits, kills and score on Windows, macOS and Linux CI runners.
- Spawn visibility: for every level and 100 seeds, every spawned hostile has head and chest line of sight from the nest at spawn.
- AI property tests: hostiles never leave their spot bounds; civilians never leave sidewalks; alert always ends after 10 s.
- Performance gate: an automated flythrough per level on a reference machine fails CI if the 99th-percentile frame time exceeds 8 ms on High at 1440p.
- Input latency check: a scripted mouse delta must move the camera in the same rendered frame.

**Milestones**

&#91;embedded content: build roadmap · 6 phases, 6 gates\]

The slice in phase 2 comes before any art so feel (input latency, scope, ballistics) is locked early; durations depend on team size, which is an open question for planning.

**Acceptance criteria for 1.0**

- [ ] All 10 levels completable in both supported modes, each with 3 stars earnable.
- [ ] Six rifles and seven upgrades purchasable, each changing play as specified.
- [ ] 144 fps High at 1440p on the reference GPU; 60 fps Low at 1080p on integrated graphics.
- [ ] Raw mouse input with no frame of camera lag; no stutter during scope zoom.
- [ ] Browser-prototype saves import correctly.
- [ ] Web build runs in current Chrome, Edge and Firefox with WebGPU.

## Sources

- [Bevy 0.20 release notes](https://bevy.org/news/bevy-0-20/), October 8, 2026: engine version, UASTC texture guidance, web limitations.
- Prototype reference: `sniper-ops.html` (Three.js r160 build), for all carried-over tuning values.

