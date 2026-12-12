# uxivil-sim

A headless simulator that renders the real shell without a display. It builds the same
`views::shell(&model)` element tree the live binary draws, lays it out at the real surface size and
paints it into a PNG with tiny-skia. Pointer and keyboard input go through `UserInterface::update`
as genuine `iced::Event`s, so `Hover`, `DragArea`, `Inert`, buttons and `text_input` behave exactly
as they do on screen.

**Verify here first.** Run a script, read the PNGs, iterate; the live shell is for a final check.

## Run

```
nix develop -c cargo run --release -p uxivil-shell --bin uxivil-sim -- scripts/sim/tour.txt --out target/sim/tour
nix develop -c cargo run --release -p uxivil-shell --bin uxivil-sim -- diff a.png b.png
```

Flags: `--out DIR` (where `shot` writes, default `target/sim`), `--scale N` (device pixel ratio),
`--anim-scale N` (the `motion::dur` / `motion::tau` scale, 1 = normal, 20 = slow motion, 0 = off),
`--unpinned` (let the island auto-hide; by default the simulator pins it so it is always on screen),
`--position top|bottom` (which screen edge the shell is docked to), `--tiles a,b,-c`, `--blocks a,b`, `--island a,b,-c`, `--board board3=a,-b` (a made dashboard's own widgets, once per dashboard; `--blocks` is the first one's)
(the saved layouts, as the state files hold them: `--tiles $(paste -sd, ~/.local/state/uxivil/tiles)` renders the user's own grid;
pointer coordinates in scripts are in the scaled frame when `--scale` is set).

`diff` prints the bounding box of the differing pixels and the changed fraction, or `identical`.

## Script grammar

One command per line. `#` starts a trailing comment; blank lines are skipped.

Every socket command is accepted verbatim — the line is handed to `uxivil_model::ipc::parse`, so
`open panel`, `toggle cal`, `edit on`, `edit grab 152 214`, `volume up`, `timer 5`, `apps query fi`
and the rest behave exactly as they do over the socket. On top of those:

| command | meaning |
| --- | --- |
| `move x y` | move the pointer |
| `press` / `release` | left button down / up at the current position |
| `click x y` | move, press, release |
| `rclick x y` | move, then a right press and release |
| `hold x y ms` | move, press, hold for `ms` of simulated time, release |
| `drag x1 y1 x2 y2 steps ms` | press at the start, walk to the end in `steps` moves over `ms` |
| `wheel x y dy` | move, then a pixel wheel event |
| `key <name>` | Escape, Enter, Down, Up, Left, Right, Tab, Backspace, Space |
| `type text` | one key event per character, a frame apart |
| `tick ms` | advance simulated time in 16 ms frames; while `model.animating()` each frame sends `Msg::Tick` and hands the widgets the redraw event the layer shell hands them, so a widget that re-checks the pointer every frame does so here too |
| `auth <stage>` | feed the polkit prompt one request at a stage: `none`, `finger`, `password`, `checking`, `wrong`, `all` |
| `clip picture` | feed the clipboard history a copied picture (with its thumbnail), one whose file is gone, and two texts |
| `screens a b …` | the compositor reports these screens, so Settings offers the screen row |
| `load cpu mem temp [disk]` | the system widget reads these percentages and degrees; disk is how full `/` is |
| `idle` | the compositor says it reports idle, so Settings offers lock and suspend after idle |
| `backlight n` | give the machine a backlight at `n` percent, so the brightness block and peek can be drawn |
| `tray n` | feed the tray the first `n` of the two stub items (a green dot with a menu, a lettered one without) |
| `notif n` | feed the bell `n` notifications, for the count badge |
| `notify-apps` | feed the bell three notifications from three different apps, for the per-app mute list |
| `mute app` | toggle whether `app` is muted on the per-app notification mute list |
| `clip remove row` | remove the clipboard entry at `row`, the way the row's own cross does |
| `wallpaper path` | the picker applies this file as the wallpaper, the way picking a thumbnail does; also samples it for the wallpaper-derived accent |
| `net up` / `net down` | Wi-Fi comes up with the stub network and access points, or goes unavailable |
| `audio up` / `audio down` | audio comes up with the stub volume, mic and stream, or goes unavailable |
| `kb up` / `kb down` | the keyboard layout service reports the stub layouts, or goes unavailable |
| `media paused` / `media none` | the stub player stops playing, or there is no player at all |
| `timer <spec>` | start a timer: `timer 25`, `timer 1h30`, `timer tea 10`; `timer cancel` stops every one |
| `scripts [n]` | feed the script service the five stub scripts (an API group of an action and two widgets, one of them a year of days; an ungrouped action and widget), or the first `n` |
| `shot name` | write `<out>/name.png` |
| `assert <check>` | fail the run when the check does not hold |

Checks: `page=<name>` (any name `Page::parse` knows, plus `root`),
`open`, `closed`, `edit=on`, `edit=off`, `animating`, `still`.

## What is simulated

The simulator owns the `Model` and drives it with the same `Msg` variants the real subscriptions
send. Services are stubbed in `sim::stubs`: audio at 40 % with a mic and one stream, a Wi-Fi network
with two known access points, one MPRIS player playing "Song — Artist" of 200 s, two notifications,
three workspaces with three windows, a month with two calendar events, a short app list and a file
listing of a temporary directory the simulator creates and removes with itself.

Effects from `Model::update` are applied the way `lib.rs` applies the pure ones. `Timer` effects go
into a scheduler that `tick` advances, so holds and debounces fire on simulated time. `Focus`,
`Keyboard` and `Region` are recorded (`sim.focus`, `sim.keyboard`, `sim.region`) and a focus request
is applied to the widget tree as a real focus operation. `Run`, `Launch` and clipboard actions are
never executed — they are logged to `sim.log`, and a handful of loaders (apps, wallpapers, calendar
sources, events, `files cd`) are answered with stub data so the pages have something to show.

## Limits

- The background is a mid-grey gradient, not the user's wallpaper, so translucent surfaces read.
- Rendering is tiny-skia, not wgpu. `vendor/iced_tiny_skia` carries a one-line fix over the crates.io
  0.13.0 release: `Renderer::draw` intersected a primitive group's frame-local clip bounds with the
  layer clip without applying the group's transformation, so every `canvas` widget (the volume,
  mic and stream sliders and the media seek track) was clipped away to nothing.
- The simulator never opens a socket, a compositor or a window, and it starts no services.
- Idle close is real in the simulator too. `Idle close` defaults to 8s, so a script that walks many
  pages with `tick 900` between them will have the panel shut under it partway down the list; every
  shot after that catches the card collapsing, not the page. Keep a run inside the idle window, or
  split it into several runs. `settle` has the same trap against a stub that never stops animating
  (the media stub plays forever): prefer a bounded `tick`.

## Picking a glyph

`cargo run --example glyphpeek -p uxivil-shell -- f0a1d f0a1c` prints each codepoint as ASCII art from
the shell's own font, so an icon is chosen by looking at it rather than by trusting a codepoint table.
