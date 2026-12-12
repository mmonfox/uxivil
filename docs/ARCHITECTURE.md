# Architecture

Written for someone joining tomorrow. Part 1 is the map; part 2 is the duplication audit and is the
part that matters; part 3 is the order to fix it in; part 4 is house rules the code already obeys.

## 1. Map

**Crates.** `uxivil-core` talks to the world (dbus, sockets, files, processes) and owns no UI state —
every service exposes a `pub fn spawn() -> watch::Receiver<T>` (or `spawn(want) -> Receiver<T>` when it
needs to be told what to watch) and a plain `T: Clone + Default + PartialEq`. There are no `Stream`s:
timer-polled services go through `poll::spawn`/`poll::spawn_kickable`/`poll::spawn_paced` (the last
choosing its next wait from the answer it just got), and each keeps an `Arc<Notify>` in a `OnceLock`
exposed as `kick()` so a write can invalidate its own poll. Most of those polls are backstops rather
than the source of news: `bus::watch` subscribes to the signals a service already emits and kicks the
poller, which is how the tray, BlueZ, NetworkManager and the MPRIS players are heard (`bus` also keeps
the one connection to each bus that all of them share). Notable outliers: `notify/server.rs` *is* the
`org.freedesktop.Notifications` D-Bus server and pushes; `hyprland.rs` reads the compositor event
socket; `caldav`'s HTTP is `curl` subprocesses; `audio.rs` is the one service still on a fixed timer,
because PipeWire has no bus to listen to.
`tray.rs` owns both halves of the freedesktop tray: it holds the `StatusNotifierWatcher` bus name, is its own Host, and
reads each item's dbusmenu on demand.
`uxivil-model` is pure:
no iced, no io, no `Instant::now()` except what is passed in; it is where all the tests live.
`uxivil-shell` is iced 0.13 views, custom widgets and layout constants.

**Message flow.** `subs.rs:9` folds every `watch` receiver plus iced events into `Message::Model(Msg)`.
`main.rs:135` calls `Model::update` (`model/mod.rs:282`) which calls `handle` (`model/handle.rs:4`) —
a flat 190-arm match, every arm one line delegating to a domain module. Domain methods take
`(…, now: Instant, fx: &mut Vec<Effect>)` and push `Effect::{Timer, Run(Action), Focus, Keyboard,
Region}` (`model/messages/traffic.rs:90`). `main.rs:153` drains the effects; `Effect::Run(Action)`
lands in `actions.rs:16`, which is the only place `uxivil-core`'s side-effecting functions are called.
A second grammar, `ipc::Command` (`uxivil-model/src/ipc.rs:5`, parsed at `:41`), arrives over the unix
socket (`uxivil-core/src/ipc.rs`, transport only) and is routed by `model/commands.rs:4`, mostly by
re-entering `handle`.

**Scripts.** Anything executable in `~/.config/uxivil/scripts` declares itself a quick action or a widget
(`uxivil-core/src/scripts.rs`, protocol in docs/SCRIPTS.md) and joins `Tile` or `Block` as `Script(&'static str)` — the
saved name `script:<id>`, interned once in `model/../scripts.rs` so a dynamic member is still `Copy`. `Ordered::admit`
lets a carrier grow when one is found; every bank that keys on an item grows through `Bank::entry`, and everything that
used to walk `Tile::ALL` now walks the ordered list, which is the one place that knows every member. A named `group`
becomes its own editor-palette section and the row's subtitle on the layout page.

**State.** `Model` (`model/mod.rs:79`) holds one struct per domain, each declared in the module that
owns its behaviour: `settings`/`emoji`/`clip`/`board`/`timer`/`playback`/`popups`/`drag`/`notices`/
`nav`/`island`/`wall`/`cal`/`edit`/`layout`/`prompt`/`launcher`/`files`/`presences`/`spaces`/`hover`/
`paging`/`tiles`/`caps`, plus the raw core samples (`clock`, `audio`, `net`, …). Eleven fields escape
that rule; see finding 17.

**Dock.** `config.position` ("top" or "bottom", `Config::at_bottom`) is the one source for which screen
edge the shell hangs from. It picks the layer anchor (`lib.rs`, restated with the margin and the input
region whenever the setting flips), the surface alignment of the bar, card, popups and toast
(`views/shell.rs`), the card and pill origins (`layout::card_top`/`pill_top`) and the reveal strip
(`Model::in_strip`). `sim/position_tests.rs` walks every page at both edges.

**Views.** `views/shell.rs:13` stacks the pill (`views/pill.rs`), the popover, the toast and the drag
ghost. `popover` → `pair` (card + palette) → `card` → `page_view` (`shell.rs:44`), a match from
`nav::View` to one `page(m, a) -> Element` per module in `views/`. Every page takes an alpha and is
built bottom-up from `widgets/kit` (`screen`/`listing`/`header`/`section`/`list_row`/`empty`/`ibtn*`/
`tile`/`switch`/`segmented`/`pill_button`/`fit_px`). `views/mod.rs:53` wraps a subtree in a presence.

**Widgets** (`widgets/`), all ours, all computing `sizing::clipped(bounds, viewport)` for the child:
`Viewport` (the only scroll area), `Transition` (cross-fade + travel), `Presence` (grow/shrink along
one axis), `Slide`/`Float`/`Inert`/`Hover`/`Icon`, `DragArea` (grab/move/drop + press-and-hold),
`Slider` and `Track` (canvas). `child_widget!`/`nested_widget!`/`element_from!` (`widgets/mod.rs:47`)
carry the shared plumbing.

**Motion.** `motion::{Anim, Switch, Chase, curves}`; `Presences` (`presence.rs:117`) is a keyed bank of
`Anim` that retains an entry while it fades out. Durations go through `motion::dur`, springs through
`motion::tau`, both scaled by `anim_scale` from `~/.config/uxivil/config`. The table is `docs/MOTION.md`.

**Files.** `~/.config/uxivil/config` and `~/.config/uxivil/calendars`;
`$XDG_STATE_HOME/uxivil/{tiles,dashboard,island,clipboard,apps,emoji,colors,reminded,notifications,
local.ics,caldav/*.ics}`; plus `~/.config/hypr/hyprpaper.conf`, which the shell rewrites but does not
own. `store.rs` is the one atomic, per-path-serialised writer (`.tmp` + rename under an async gate), and
since stage 2 every writer goes through it; bounded most-recent lists go through `mru.rs` on top of it.

**Tests.** `uxivil-model/src/model/tests/` (17 files, one per surface, plus `support.rs` and a
frame-stepping continuity harness in `tests/mod.rs:19`); inline `mod tests` next to the code for
`presence.rs`, `ipc.rs`, `tiles.rs`, `blocks.rs`, `motion/`, and in `uxivil-shell` for `layout.rs`,
`widgets/kit/measure.rs`, `widgets/sizing.rs`, `widgets/kit/rows.rs`.
`nix develop -c cargo test -p uxivil-model -p uxivil-shell -p uxivil-core`.

## 2. Duplication audit

26 findings: **4 L**, **12 M**, **10 S**. Findings 1–20 are the shell and model; 21–26 are `uxivil-core`.

### L1 — Three copies of "ordered on/off set of an enum" — DONE

`Tiles`, `Blocks`, `PillItems` are now type aliases of `ordered::Ordered<T>` (`ordered.rs`), one
`Vec<(T, bool)>` with `T: Named` supplying `ALL`/`name`/`parse` plus three hooks the old copies had
hard-coded in different shapes: `default_on(self, saved)` (Tile's "only default-on tiles light up when
there was no file at all"), `locked_on` (the pill clock can never be hidden), `pinned` (apps/bell hold
the island's ends). `from_names`/`names`/`all`/`shown`/`hidden`/`is_on`/`index`/`set_on`/`move_to`/
`move_before`/`toggle`/`shown_index` are implemented once; `move_to` clamps against however many
front/back-pinned items exist instead of a hard-coded range, which is what let `PillItems`' asymmetric
clamp and `Tiles`/`Blocks`' full-range clamp share one body. The forwarding `Ordered` trait in
`drag.rs` is gone; `place` is now generic over `Ordered<T: Named>` directly.
**Tests:** `ordered.rs` has the round-trip/clamping table test across all three carriers plus the
`Named` contract; every existing `tiles.rs`/`blocks.rs`/`pill_items.rs`/`tests/drag.rs`/
`tests/tiles_page.rs` test still runs unchanged against the aliases.
**Size:** 398 lines removed from the three carriers and `drag.rs`, 197 added in `ordered.rs` — net 201
lines deleted.

### L2 — Two reorder engines: `layout_page.rs` duplicates `drag.rs`

Same concept — "drag to reorder an ordered collection, chase positions, save on drop" — implemented
twice with different item enums:

| concern | `drag.rs` | `layout_page.rs` |
|---|---|---|
| item enum | `Item` `:36` | `LayoutRow` `:26` — same three carriers |
| all items | `Item::all` `:51` | `LayoutRow::all` `:33` — same chain |
| availability | `item_available` `:379` | `layout_available` `:114` — identical |
| is_on / index | `is_on` `:428`, `set_on` `:436` | `layout_is_on` `:122`, `layout_index` `:130` |
| save dispatch | `save` `:450` | `layout_toggle` `:158` **and** `layout_drop` `:226` — three copies |
| position bank | `pos: Vec<(Item, Chase)>` `:262` | `pos: Vec<(LayoutRow, Chase)>` `:73` |
| lift | `lift: Anim` `:255` | `lift: Anim` `:75` |
| grab/move/drop | `edit_grab/move/drop` `:726-866` | `layout_grab/move/drop` `:191-232` |
| step/moving/snap | `:641/:681/:632` | `:234/:245/:249` |

Genuinely different: `drag.rs` is 2-D with `Rect`/`Geom`/morph/ghost; `layout_page.rs` is 1-D in index
space. So ~120 of `layout_page.rs`'s 258 lines are a second copy of the dispatch tables and the
animation plumbing. Nothing tests the two against each other, so they can drift silently.
**Home:** `LayoutRow` becomes `Item` (add an ordering helper for the page's section split); the four
dispatch matches move to `impl Item` in `drag.rs` and both engines call them; `layout_page.rs` keeps
only the 1-D cursor maths.
**Risk:** medium — `tests/tiles_page.rs` and `tests/drag.rs` cover the two paths separately but not
their equivalence; write that test first.
**Size: L**

### L3 — One "list row" concept, seven builders

`kit::list_row` (`widgets/kit/rows.rs:88`) is the canonical one (wifi, bluetooth, sources, power,
keyboard, color, audio-radio). Alongside it: `views/files.rs:152 face` (own padding, own hover wash,
own row height), `views/clipboard.rs:38 entry_row` (same again), `views/apps/extras.rs:27 face`
(different radius + `cell_bg`/`hover_bg`), `views/calendar.rs:171 agenda_row` (bare `row!`, no button),
`views/tiles.rs:51 list_row` (its own name, own padding), `views/settings.rs:57 row_of`. Each re-derives
its own lead/title/tail widths from different constants, and each re-implements the identical
`background: hovered.then(wash(0.06 * a))` button style.
**Home:** one `kit::rows::Row` builder — `Row::new(lead, title).sub().tail().press().selected().hover()`
— returning the single face; the per-page width budgets become `Row` presets.
**Risk:** medium-high — this is where the even-spacing rule bites; every page's insets must be asserted
in `layout.rs` tests before touching it.
**Size: L**
**Partly done:** `kit::rows.rs` grew `list_row_el` (a `row_face` wash/padding core shared with
`list_row`, taking a pre-built title element so each page keeps its own text-fit style — mid-ellipsis
for paths and titles, end-ellipsis for labels). `views/apps/extras.rs::file_row`/`window_row`,
`views/clipboard.rs::entry_row` and `views/files.rs::face` now call it; their own `.padding(...)`,
`background: hovered.then(wash(0.06*a))` and `border: radius(10.0)` blocks are gone, and
`extras.rs`'s row radius/wash (`cell_bg`/`hover_bg`, `APP_CELL_RADIUS`) no longer apply to these two —
only `answer`/`quick` still use the page-local `face`, since those aren't repeating rows. Still
separate: `views/calendar.rs::agenda_row` (a bare `row!` with no button/click target and a four-column
time+dot+title+tail layout — doesn't fit the lead/title/tail shape without a new row kind),
`views/settings.rs::row_of` (label+control, no lead icon, no hover/press wash at all), and
`views/tiles.rs::list_row` (its own drag-reorder concerns). `layout.rs`'s `mod row_tests` and
`sim/row_tests.rs` assert the converted rows' PAD inset and hover-stability.

### L4 — "Hover reveals a button" implemented nine times

Nine `Msg` variants (`handle.rs:36-40, 54, 125, 179, 187`), seven separate hover fields
(`board.rs:9`, `notifications.rs:6`, `calendar.rs:11`, `files.rs:17`, `popups.rs:23`,
`chrome.rs:6-9`'s three, `drag.rs:90`'s `Vec<(Item, Anim)>`), nine presence keys
(`ClipRow`, `FilesRow`, `CalRowDelete`, `NotifDismiss`, `CopyHint`, `AppCell`, `TilesEdit`, …), and nine
`Hover::new(...)` call sites — each wiring the same "index hovered → presence on → swap tail via
`swap_alphas` + `Transition`" pattern (`clipboard.rs:41`, `files.rs:176`, `calendar.rs:172`,
`notif.rs:38`, `color.rs:29`).
**Home:** a `model::hovers::HoverRows { rows: HashMap<Key, usize> }` plus one `Msg::Hover(Key, usize,
bool)` arm, and a `kit::reveal(tail, action, k)` view helper that owns the swap.
**Risk:** medium — nine call sites, all mechanical; presence keys stay as they are.
**Size: L**

### M5 — `sync_presences` is a 148-line straight line, and presence keys are enumerated four times

`model/chrome.rs:13-161`: a 40-line locals preamble (to dodge the borrow checker) followed by ~70
`p.set(...)` calls, six parallel `Vec<(_, bool)>` builds (`:29-34`) feeding six parallel loops
(`:55-72`), then a `retire` predicate (`:142-151`) that re-enumerates the transient keys already listed
in `Key::transient` (`presence.rs:101`). The four key mappers — `tile_key` (`features.rs:44`),
`block_key` (`drag.rs:321`), `pill_key` (`drag.rs:339`), `pal_key` (`drag.rs:331`) — each have a
one-for-one consumer trio (`shown_tiles`/`shown_blocks`/`shown_pill_items` and their `hidden_` twins).
**Home:** `Key::transient` becomes the single source for `retire`; the six item loops collapse to one
once L1/L2 land (`for item in Item::all()`); the remaining `p.set` calls split into per-domain
`fn presences(&self, p: &mut Presences, now)` methods called from `chrome.rs`.
**Risk:** low — presence lifetimes are covered by `presence.rs:216-335` and the continuity harness.
**Size: M**

### M6 — Six hand-rolled keyed animation banks beside `Presences`. DONE.

`Drag.hover: Vec<(Item, Anim)>` (`drag.rs:259`), `Drag.pos: Vec<(Item, Chase)>` (`:262`),
`LayoutPage.sw: Vec<(LayoutRow, Anim)>` (`layout_page.rs:72`), `LayoutPage.pos` (`:73`),
`TileEdit.on: Vec<(Tile, Anim)>` (`tiles_edit.rs:5`), `TileEdit.span: Vec<(Tile, Chase)>` with its own
`step_tile_spans`/`tile_spans_animating` methods. Each repeated the same four operations:
linear-search accessor, `rescale` loop, `step` loop, `snap` loop. `Presences` (`presence.rs:117`) was
exactly this for `Anim` and already did retention correctly.
**Home:** `motion::Bank<K, M>` (`motion/bank.rs`) — a `Vec<(K, M)>` with `get`/`get_mut`/`set`/`entry`/
`remove`/`iter`/`iter_mut`/`keys`/`step`/`rescale`/`active`/`retire`. `Presences` is now
`Bank<Key, Anim>` with its arrival/priming/transient-key retention layered on top unchanged; the other
five banks (six counting `TileEdit.span`) all converted the same way. The two banks whose stepping was
a pure one-to-one wrapper around a single bank (`TileEdit.on`/`step_tile_spans`) had their bodies
inlined at the one call site in `tick.rs` and the one check in `animating()` — no `step_*`/`*_animating`
wrapper survives per bank; `layout_moving`/`drag_moving` remain because they roll up a bank together
with other domain state (a lift `Anim`, a live drag flag), not a single bank in isolation.
**Risk:** low-medium — `rescale` must keep hitting every entry or slow-motion inspection breaks.
**Size: M**
*Test:* `motion/bank.rs` inline tests (step, active, rescale mid-flight keeps progress, retire drops
settled-off keys and keeps the rest); `presence.rs`'s extended inline tests
(`rescaling_mid_flight_keeps_progress_instead_of_restarting`,
`arriving_again_mid_fade_snaps_straight_back_to_shown`).

### M7 — Six presence mirrors kept by hand, when `Presences` already does it

`Launcher.{windows_seen, expr_seen, answer_seen, quick_seen, files_seen}` (`launcher.rs:66-70`),
updated by five near-identical `if !x.is_empty() { x_seen = x.clone() }` blocks (`launcher.rs:292-304`);
`hits_seen` (`:73`), updated in `mod.rs:259` and cleared from `chrome.rs:157` *by asking a presence* —
proving the mechanism was to hand; `Files.prev` (`files.rs:16`), the same idea under a different name,
gated by `Files.view: Switch<u64>` instead; `Prompt.pw_last` (`chrome.rs:20`). Meanwhile `nav.view`,
`cal.page`, `launcher.page`, `island.slot` and `playback.who`/`playback.art` do the same job correctly
through `Switch::prev()`.
**Home:** one `motion::Held<T>` — "the value to draw while `k > 0`" — wrapping `Switch` semantics for
non-`Copy` payloads; every mirror becomes `Held<T>::get(presence_k)`.
**Risk:** medium — the launcher's mirrors are what stop the grid flickering mid-query; `tests/launcher.rs`
covers it but add a fade-out assertion first.
**Size: M**

### M8 — Seven thread-local image caches, three eviction policies — PARTLY DONE

**Done (2026-10-04):** `widgets/kit/picture.rs` `Pictures<K>` is the one decoded-image cache: a key and the
picture it was made from, re-uploaded when the picture under a key changes, trimmed by `keep(alive)`. Wallpaper
thumbnails, file thumbnails, app icons, tray icons, notification art and clipboard pictures use it, and
`views::forget` is the one place the shell and the simulator trim them. Still separate: album art
(`views/root.rs`), the stencil tint cache, emoji rasters and window-class icons.

`views/root.rs:22` (album art, LRU-ish cap 8, evicts an arbitrary key), `views/popups.rs:38` and
`widgets/kit/stencil.rs:9` (notification art, `forget(alive)` called from the view),
`views/apps/cell.rs:14`, `views/apps/extras.rs:109` (window class icons), `views/emoji.rs:179`,
`views/wall.rs:21` — the last four grow without bound for the process lifetime.
**Home:** `widgets/art.rs` — one `Cache<K>` with a stated cap and one `forget(alive)`; each site passes
a key and a loader.
**Risk:** low; memory behaviour changes for the better.
**Size: M**

### M9 — Four progress-bar implementations

`widgets/slider.rs` (canvas, draggable, ear-guarded), `widgets/track.rs` (canvas, draggable, no guard —
`fraction_at`/`value_at` are the same idea twice), `views/timer.rs:54 track` (two nested containers with
`FillPortion`), `views/pill.rs:58` Peek::Volume fill (containers again, third rounding of the same
maths).
**Home:** `widgets/bar.rs` — one canvas `Bar { value, alpha, height, grab: Option<Grab> }`; `Slider` keeps
only the handle and the ear guard.
**Risk:** low-medium — the ear guard (`slider.rs:46 press`) is a user-visible non-negotiable; it must
move verbatim.
**Size: M**

### M10 — Four geometry types for one rectangle. DONE.

`uxivil-model/src/geom.rs` — `Rect` with `center`/`contains`/`has`/`right`/`bottom` and one `nearest`.
`tiles::Cell` and `blocks::Slot` are now `pub type` aliases of `geom::Rect`; `tiles::slot_at` and
`blocks::slot_at` both call `geom::nearest`; `model::drag::Rect` re-exports `geom::Rect`.
*Test:* `geom.rs` inline tests, plus `model/tests/drag.rs`'s
`a_known_grid_answers_slot_at_hit_and_inside_the_same_way_before_and_after_the_geometry_merge`.

`drag::Rect {x,y,w,h}` + `has`/`center` (`drag.rs:18`); `tiles::Cell {x,y,w,h}` + `center`
(`tiles.rs:305`), with `tiles::hit` (`:368`) re-implementing `Rect::has` and `tiles::slot_at` (`:346`)
re-implementing nearest-centre; `blocks::Slot {y,h}` + `center` (`blocks.rs:127`), with
`blocks::slot_at` (`:152`) the 1-D copy of the same search — and `blocks::rows` (`:160`) already returns
`tiles::Cell`. `Geom` (`drag.rs:185`) stores the same tiles twice, once as `Cell` and once as `Rect`.
A third nearest-slot search is open-coded in `drag::sample_slots` (`drag.rs:747`).
**Home:** `uxivil-model/src/geom.rs` — `Rect`, `Rect::has`, `Rect::center`, `nearest(rects, x, y)`.
`Cell` becomes `Rect`; `Slot` becomes a `Rect` with `w = 0`.
**Risk:** low — heavily tested by `tests/drag.rs` and `tiles.rs` inline tests.
**Size: M**

### M11 — Page headers: one kit, four bypasses

`kit::screen` (`kit/mod.rs:46`) + `kit::header` (`rows.rs:20`) + `kit::listing` (`scroll.rs`, adds the
scroll) is the language. Bypassing it: `views/files.rs:27 header` (breadcrumbs, own back button, own
right-slot loop — a copy of `kit::header`'s body), `views/emoji.rs:82 head` (title↔search swap),
`views/calendar.rs:28` (month pill + four icon buttons, no header at all), `views/color.rs:17` (calls
`header` directly then hand-rolls the body column).
**Home:** `kit::screen` grows a `Head` enum — `Head::Title(&str)` | `Head::Custom(Element)` — and owns
the back button, the right slot, `HEADER_GAP` and `HEADER_H` for all five.
**Risk:** medium — headers own the top edge inset; `layout.rs` needs a test per page first.
**Size: M**

### M12 — Swipe-to-dismiss twice

`model/notifications.rs:24-44` (`drag_start`/`drag_move`/`drag_end`) and `model/popups.rs:162-189`
(`popup_drag_*`) are the same `Chase::new(dx, tau(scale, 0.05))` + threshold + fly-out, differing only
in `NOTIF_FLY_PX` vs `POPUP_FLY_PX`. The views mirror it: `views/notif.rs:46-55` and
`views/popups.rs:99-101` both do `Hover → Slide → DragArea(Axis::Horizontal)` with the same fade
formula spelled two different ways (`notif.rs:47` vs `popups.rs:68`).
**Home:** `model::swipe::Swipe { dx: Chase, fly: f32 }` with `start/move/end -> Option<Dismissed>`, and
a `kit::swipeable(el, dx, msgs)` view helper.
**Risk:** low — `tests/notifications.rs` and `tests/popups.rs` cover both.
**Size: M**

### M13 — Icon resolution, four paths — core half DONE

Desktop-app icons come pre-rasterised on `App.icon_rgba` (`views/apps/cell.rs:18`); window icons are
resolved lazily by class through `apps::class_icon_names` → `icon_theme::find` → `apps::rasterize`
(`views/apps/extras.rs:113`); file/mime icons are a glyph lookup `icons::file_kind`; tile and status
icons are `&'static str` glyph constants (`icons.rs`). Notification icons go through *two* paths,
raw (`views/popups.rs:42`) and masked-and-tinted (`widgets/kit/stencil.rs:22`).
A fifth resolver already exists and is misfiled: `notify/server.rs:149 icon_named` is exactly the
generic "name → path-or-theme-lookup → rasterize" step, living inside the D-Bus server.
**Home:** `uxivil-core/src/apps/icon.rs` — `icon_for(names: &[String]) -> Option<Icon>` (move
`icon_named` there and generalise to a list, serving the window-class and notification paths); the
shell keeps only `art.rs` with `fn handle(Source) -> Option<Handle>` over a `Source` enum
(`App`, `WindowClass`, `Notif { tinted }`, `Path`), sharing the cache from M8.
**Risk:** low-medium — `class_icon` caches negatives conditionally (`extras.rs:127`); keep that.
**Size: M**

### S14 — Confirm-by-second-tap, twice — DONE

`board.rs:67-85` (`clip_clear` / `clip_clear_idle`, `Board.confirm`, `Board.gen`) and
`settings.rs:165-186` (`reset_layout` / `reset_layout_idle`, `Settings.confirm`,
`Settings.reset_gen`) are a copy-paste down to the `Duration::from_millis(dur(self.run.anim_scale,
CONFIRM_MS))` line and the `island.touch(now)`. The views duplicate it too: `views/clipboard.rs:18-27`
and `views/settings.rs:39-47` are the same `swap_alphas` + `Transition` five lines apart.
**Home:** `model::confirm::Confirm { armed: bool, gen: u32 }` with `armed()/disarm()/tap(scale,
idle_msg_ctor, fx) -> bool` and `Confirm::expire(g)`; `Board` and `Settings` each hold one field of
it, `clip_clear`/`clip_clear_idle` and `reset_layout`/`reset_layout_idle` are thin callers.
The two view helpers (`views/clipboard.rs::clear`, `views/settings.rs::reset`) were left separate:
one swaps an icon button for a text pill, the other swaps a pill for a pill with different copy —
different shapes doing the same job, not a second implementation of the same one, so no
`kit::confirm_button` was added.
**Size: S**

### S15 — Three save actions and three call sites each — DONE

`Action::{SaveTiles, SaveDashboard, SaveIsland}` (`traffic.rs:64`) are matched on in three places
(`drag.rs:450`, `layout_page.rs:158`, `layout_page.rs:226`) and forwarded by three near-identical core
functions (`config.rs:105/113/121`) that all call `save_state` (`config.rs:131`).
**Home:** `Action::SaveLayout(Which, Vec<String>)`; `config::save_state(name, lines)` becomes public.
Falls out of L1/L2 almost for free.
**Risk:** very low. **Size: S**

### S16 — Two identical `m:ss` formatters — DONE

`model/timer.rs:76 clock_text` and `model/player.rs:87 time_text` have the same body
(`format!("{}:{:02}", secs / 60, secs % 60)`) with the same 99:59 clamp; only a `.ceil()` differs.
`Knob::shown` (`settings.rs:81`, `"2.2s"`) is a third. Core adds five more ad-hoc sites with no shared
helper: `notify/mod.rs:42 age` (now/m/h/d), `session.rs:19 uptime` (d/h/m), `events.rs:31 span`
(`HH:MM–HH:MM`), `local.rs:42 stamp` (`HH:MM:SS`, hand-rolled), `caldav/sync.rs:62 stamp` (DAV
`YYYYMMDDTHHMMSSZ`) — plus `now_unix()` written twice verbatim (`local.rs:145`,
`notify/server.rs:411`) and a size ladder in `files.rs:68 size_text`.
**Home:** `uxivil-core/src/clock.rs` — `mmss`, `hms`, `secs_short`, `age`, `now_unix`, `stamp_utc`;
`size_text` stays where it is.
**Risk:** none. **Size: S**

### S17 — Eleven loose fields on `Model`. DONE.

`sw_wifi`/`sw_bt`/`sw_dnd` (`mod.rs:91-93`, three bare `Anim`s hand-rescaled at `settings.rs:227` and
hand-stepped at `navigation.rs:136`), `list: Scroller`, `peek_vol`, `vol_shown` (`:101-103`),
`tile_columns` (`:109`, a second copy of `settings.cfg.tile_columns` synced by hand at
`settings.rs:126`), `night`, `colors`, `wifi_busy`, `bt_busy` (`:123-128`).
**Home:** the switches joined a new `Radios` struct in `model/radios.rs` (`sw_wifi`/`sw_bt`/`sw_dnd`,
`night`, `wifi_busy`, `bt_busy`, one `rescale`); `peek_vol`/`vol_shown` joined a new `Levels` struct in
`model/levels.rs`; `list: Scroller` joined `Paging` in `model/paging.rs`, the struct that already drove
its content and wheel; `tile_columns` is gone, every reader uses `settings.cfg.tile_columns` directly;
`colors` joined a new `ColorPick` in `model/picker.rs`, the peer of `EmojiPick`/`WallPick` it always
should have been (`night` did not pair naturally with it, so it stayed with the other radios instead).
**Risk:** very low, purely mechanical. **Size: S**
*Test:* `model/tests/settings.rs`'s `slow_motion_still_rescales_every_switch_when_the_speed_changes`
(`anim_scale = 20`, all three radio switches still mid-flight a tenth of a second in).

### S18 — The text-input style block, six times — DONE

The same nine-line `text_input::Style { background: surface(0.35 * a), border: radius 9 width 1
outline(a), … }` appears verbatim at `views/wifi.rs:65`, `views/files.rs:69`, `views/sources.rs:88`,
`views/calendar.rs:62`, `views/apps/mod.rs:83`, `views/emoji.rs:109`.
**Home:** `kit::field(placeholder, value, id, on_input, on_submit, a)`.
**Risk:** none. **Size: S**

### S19 — Segmented pill styled twice — DONE

`kit::segmented` (`kit/controls.rs:145`, with `segmented_in` at `:149`) and `views/timer.rs:24 presets` build the identical button —
same `SEG_H`, same `hover.max(if on { 0.13 })` wash, same half-height radius — differing only in a fixed
width.
**Home:** `kit::segmented` gains an optional fixed cell width; `timer.rs` calls it.
**Risk:** none. **Size: S**

### S20 — Three "empty state" renderings — DONE

`kit::empty` (`rows.rs:41`, icon + line, used by ten pages) versus two bare one-liners:
`views/root.rs:275` ("No tiles — long-press to edit") and `views/root.rs:506` ("Everything is on the
dashboard"), both with their own `EMPTY_LINE_H` and `line_height(1.2)`.
**Home:** `kit::empty_line(text, a)` beside `kit::empty`, so there are two deliberate shapes, not three
accidental ones. **Risk:** none. **Size: S**

### M21 — `store.rs` exists and nine of thirteen writers bypass it — DONE

Atomic, per-path-serialised: `config::save`/`set` (`config.rs:191/220`), `config::save_state`
(`:141`), `config::reset_layout` (`:135`), `clipboard::save` (`clipboard.rs:114`). Raw `fs::write`,
no lock, no temp file: `apps::remember` (`apps/mod.rs:127`), `emoji::remember`
(`emoji/mod.rs:107`), `color::write_history` (`color.rs:148`), `reminders::save`
(`reminders.rs:83`), `notify::server::remember` (`notify/server.rs:492`), `local::write`
(`local.rs:142` — a read-modify-write of the whole `local.ics` with no lock, called from `add` `:149`
and `delete` `:162`), `caldav::sync::fetch` (`caldav/sync.rs:132`), `caldav::account::add`
(`caldav/account.rs:106`), `wallpaper::remember` (`wallpaper.rs:156`).
The `local.ics` one is a real bug waiting: two `CalAdd`s in flight can lose an event.
**Home:** `store::write` / `store::update` for all of them; no new code, just call sites.
**Risk:** low, but `caldav/sync.rs` writes from a blocking task and `notify/server.rs` from the D-Bus
task — both need the async `store` API, so each call site needs its await point checked.
**Size: M**

### M22 — "Bounded most-recently-used list of strings" written four times — DONE

`apps::remember` (`apps/mod.rs:118-128`), `emoji::promote`+`remember` (`emoji/mod.rs:88-108`),
`color::write_history` (`color.rs:140-149`), `clipboard::push` (`clipboard.rs:76-91`) — all four
retain-out the item, `insert(0, …)`, `truncate(max)`, and write one line per entry; the first three
also each re-derive the state path and each skip `store`.
**Home:** `uxivil-core/src/mru.rs` — `promote(&mut Vec<String>, item, max)` plus
`load(name, max)` / `save(name, &[String])` on top of `store` and `config::state_path`. Collapses M21's
worst four call sites at the same time.
**Risk:** low — the codecs differ (clipboard escapes newlines, `clipboard.rs:31/45`); keep the codec a
parameter. **Size: M**

### M23 — `notify/server.rs` is two modules in one file — DONE

568 lines: a D-Bus interface plus notification store (`:26-350`) and an independent history
persistence layer (`:411-506` — `anchor`, `unix_of`, `instant_of`, `encode`, `decode`, `remember`,
`recall`), which is self-contained and already separately tested at `:510-560`. `events.rs` (397) has
the same shape: an ICS lexer and RRULE engine (`:87-285`) plus source loading and ordering (`:308-336`).
**Home:** `notify/history.rs` and `events/{parse,load}.rs`.
**Risk:** none — pure file moves. **Size: M**
`notify/server.rs` keeps the D-Bus interface and `Store`; `notify/history.rs` holds `Record`, `Anchor`,
`encode`/`decode`/`remember`/`recall` and their tests, reaching the store through two narrow
`pub(super)` accessors (`server::current_items`, `server::restore`) instead of the private `Store`
itself. `events/mod.rs` keeps `Event`, `ord` and the shared constants; `events/parse.rs` has the ICS
lexer, RRULE engine and their tests; `events/load.rs` has `load`/`month`/`order`/`month_range` and the
month-window test. Every caller (`quickadd.rs`, `reminders.rs`, `caldav/sync.rs`, `local.rs`, the shell
and model crates) kept compiling unchanged against `crate::events::*`.

### S24 — The state-path block, twelve copies — DONE

The same six lines (`XDG_STATE_HOME` → `HOME/.local/state` → `temp_dir`, then `.join(name)`) appear at
`config.rs:93`, `apps/mod.rs:106`, `emoji/mod.rs:80`, `color.rs:118`, `reminders.rs:24`,
`clipboard.rs:23`, `notify/server.rs:415`, `caldav/sync.rs:39`, `local.rs:12`; the `XDG_CONFIG_HOME`
variant at `config.rs:41`, `caldav/account.rs:39`, `wallpaper.rs:136`.
`config.rs:93 state_path(name)` is already the generalisation.
**Home:** make `config::state_path` and `config::config_path` public; delete the other eleven.
**Risk:** none. **Size: S**

### S25 — Two percent-decoders — DONE

`files::unpercent` (`files.rs:114`, with careful multibyte handling via `hex_byte` `:132` and a
regression test at `:333`) and `wallpaper::percent_decode` (`wallpaper.rs:188`, the naive version).
`xml::unescape` (`xml.rs:72`) and `media::unescape` (`media.rs:80`) are a separate, genuine pair —
XML entities versus MPRIS string escapes — and should stay apart.
**Home:** `uxivil-core/src/url.rs::unpercent`, taking the `files.rs` implementation.
**Risk:** none — the better implementation wins. **Size: S**

### S26 — The gated poll loop, copied — DONE

`clipboard.rs:126-166` and `profiles.rs:79-111` are near-identical: the same `want: watch::Receiver<bool>`
gate, the same `select! { sleep | kick | want.changed }` while watching versus
`select! { kick | want.changed }` while idle, the same break-on-error. `poll::spawn_kickable`
(`poll.rs:15`) covers the ungated case for eight other modules but not this one.
**Home:** `poll::spawn_gated(every, want, probe)` beside it.
Genuinely bespoke and staying so: `audio.rs:130` (write-in-flight generation checks so a poll cannot
clobber a just-issued volume change), `files.rs:275` (demand-driven, no timer), `caldav/sync.rs:232`,
`notify/mod.rs:127` (merges a push feed with a poll feed).
**Risk:** low. **Size: S**

### M27 — "A removed row keeps fading in place" hand-rolled twice, missing a third time — DONE

`Spaces.leaving: Vec<hyprland::Workspace>` (`workspaces.rs:6`, pushed in `ws_sample`, swept in `tick.rs`
against `Key::Ws`) and `Notices.leaving: Vec<(usize, Notif)>` (`notifications.rs:5`, pushed with a
by-hand index-shift in `navigation.rs::drop_notif`, swept in `chrome.rs` against `Key::Notif`) are the
same idea twice: remove the thing from its live list at once, but keep its value in a side list, keyed,
until its presence (set to `false` the same frame) reaches zero — then drop it. `Board` (clipboard) had
no third copy; it had nothing at all, so `clip_remove` dropped a row's only value the instant it
happened and the Motion rule's "what is drawn is the presence set, not the resting list" did not hold
for it — every row below snapped up in one frame.
**Home:** `uxivil-model/src/leaving.rs` — `Leaving<K, T>`, a `Vec<(K, T)>` with `enter` (push once per
key), `sweep(alive)` (retain while a predicate holds, called with the same `Presences::shown`/`k` check
each consumer already used), and `keys`/`values`/`values_mut`/`iter` for the two shapes consumers need
(`Spaces` reads the value back for `ws_dots`; `Notices` and the new `Board.leaving` bundle a remembered
list position into the value and correct it in `values_mut` on every further removal, so a departing
notification or clipboard row is spliced back into the view at the slot it left, not appended at an
end it never had).
`Key::ClipRow` was also fixed in the same change: it is `Board`'s hover-reveals-the-remove-cross
presence (the `NotifDismiss` of clipboard rows) and was keyed by row index, which "Identity, never
position" forbids — a row shifting up after an earlier removal would inherit whatever reveal state the
index above it happened to have. It is now keyed by `presence::id_of(&entry)`, and a new
`Key::ClipEntry(u64)`, mirroring `Key::Notif(u32)`, is the row's own presence that the view wraps in
and that `Board.leaving` is swept against.
**Not converted:** the launcher's app-grid `Cells.seen: HashMap<String, Slot>` (`launcher.rs:88`) looks
like a third instance (`animated_cells` computes a `leaving` list by filtering `seen.keys()` against
what currently has a slot, `launcher.rs:542`) but is a different shape: `seen` is the *only* copy of a
cell's position, live or leaving, each entry carrying its own `Chase` that must keep stepping toward a
possibly-moving target cell every frame a page is open, not a value that is cheap to look up and hand
to the view un-animated. Forcing it onto `Leaving<K, T>` would mean either splitting position-chasing
out of the live path too (a bigger, unrelated change) or teaching the mechanism about per-entry
animated targets, which would stop it being one generic thing. It stays as it is.
**Risk:** low — the two existing consumers' call sites change shape but not behaviour; their tests were
not touched.
**Size: M**
*Test:* `leaving.rs` inline tests (duplicate `enter` is a no-op, `sweep` drops what a predicate rejects,
`values_mut` lets every entry be corrected in place); `tests/quick.rs`'s
`nothing_leaves_the_clipboard_until_something_is_removed`,
`removing_one_entry_keeps_it_fading_in_place_while_the_list_below_it_closes_up`,
`removing_the_last_entry_hands_the_row_height_to_empty_without_a_dip` (the last asserts
`Key::ClipEntry`'s falling k and `Key::ClipEmpty`'s rising k sum to 1 at every tick, the same
complementary check `notifications.rs`'s equivalent test already made of `Key::Notif`/`Key::NotifEmpty`);
`sim::row_tests::removing_a_clipboard_entry_glides_the_rows_below_it_up_instead_of_snapping` (the card's
bottom edge falls monotonically, with no single frame moving more than half the total distance, and at
least one frame strictly between the before and after heights).

**Follow-up (2026-10-04):** the gesture messages themselves were still index-keyed —
`Msg::ClipRemove(usize)`, `Msg::ClipHover(usize, bool)`, `Msg::ClipDragStart(usize, f32)`,
`Board.hover: Option<usize>`, `Board.swipe: Swipe<usize>` — the same mistake `Key::ClipRow` had, one
layer further down. It stayed invisible until the clipboard history started following every copy live
(`wl-paste --watch`): a fresh entry pushed to the front mid-swipe or mid-hover shifted every index below
it, so the gesture landed on whatever now sat at the old position instead of the row under the pointer.
Moved to `u64` ids (`presence::id_of`), the exact shape `Notices.hover: Option<u32>` /
`Notices.swipe: Swipe<u32>` already use — `Swipe<K>` was already generic, so this crate needed no new
mechanism, only the same one applied one layer deeper. `list_at`/`list_to` (`listing.rs`) are the one
place index and id meet, translating at the boundary the same way their existing `Page::Notif` arms
already did, so keyboard navigation did not need to change. `clip_remove`'s unconditional
`self.board.hover = None` on every removal (index-era: any removal invalidated every index, so clearing
was the only safe move) was dropped to match `drop_notif`, which never clears `Notices.hover` on
removal — an id survives a removal that is not its own, so clearing it was never correct once hover was
identity-keyed, only hidden by the index scheme it replaced.
**Test:** `model::tests::quick::an_entry_arriving_mid_swipe_does_not_change_which_entry_the_swipe_removes`,
`model::tests::quick::an_entry_arriving_while_its_cross_is_hovered_and_pressed_does_not_change_which_entry_is_removed`.

### Not findings (checked, already single-homed)

Fuzzy matching is one function (`uxivil-core/src/fuzzy.rs:1`) — though the five score-collect-sort
pipelines around it (`launcher.rs:318`, `launcher.rs:341`, `files.rs:180`, `apps/search.rs:5`,
`emoji/mod.rs:51`) all build `(score, recency, item)`, sort descending with a name tiebreak and
`take(limit)`, and are worth one `fuzzy::rank` helper. XML parsing is one home (`xml.rs`); `caldav/`
has no parser of its own. The IPC split is correct: `uxivil-core/src/ipc.rs` is transport only and
never inspects a line, `uxivil-model/src/ipc.rs:41` is the whole grammar with an exhaustive table test
at `:92`. `poll::spawn_kickable` genuinely serves eight modules, and `poll::spawn_gated` now serves the two gated ones. Text measurement is one home (`widgets/kit/measure.rs`: `text_px`, `fit_px`,
`fit_mid_px`, `wrap_px`) with no rivals. Tooltips are one home (`with_tip`, and `with_tip_when` /
`ibtn_tip` / `ibtn_tip_sized` are thin wrappers, not copies). Scroll is one home (`Viewport` +
`kit::scroll`/`scroll_in`/`listing`); `kit::page_end` was an identity function and is deleted. `handle.rs` and `actions.rs` are long but are dispatch tables, which is what
they should be. Only one core function exceeds 80 lines (`icon_theme/index.rs:27 parse_index`, 81, and
it should reuse the INI primitives sitting below it at `:109`).

## 3. Refactor order

Each stage is behaviour-preserving and sized for one worker in one session. Later stages get easier
because earlier ones remove the dispatch tables they would otherwise have to touch.

1. **Free wins. DONE.** S16, S18, S19, S20, S24, S25, S26, and `kit::page_end` deleted. New homes:
   `uxivil-core/src/clock.rs` (time text), `uxivil-core/src/url.rs` (percent decoding),
   `poll::spawn_gated`, `config::{config_home,state_home,config_path,state_path}`,
   `kit::field`, `kit::empty_line`, `kit::segmented_in`.
   *Tests:* `clock.rs` (7), `url.rs` (2), `poll.rs` (2), `layout.rs` (1). `wifi.rs`'s password field
   was listed under S18 but is a different style (no border, radius 10, `surface_container_high`) and
   stayed as it is.
2. **Durability (M21, then M22). DONE.** Every writer goes through `store`; the four MRU lists live in
   `uxivil-core/src/mru.rs`. `store` gained `write_soon`/`update_soon` for the sync callers
   (`apps::remember`, `emoji::remember`, `color::remember`, `notify::server::remember`,
   `wallpaper::remember`); `local::{add,delete}`, `caldav::account::add`, `caldav::sync::fetch` and
   `reminders::save` became `async` and go through `store::{update,write}`.
   *Tests:* `local.rs` (2 — two quick-adds in flight keep both events; an add and a delete interleave
   cleanly), `mru.rs` (5), and the colour history test moved onto `mru`.
3. **Core file splits (M23). DONE.** `notify/history.rs`, `events/{parse,load}.rs`. Pure moves, and they
   give `icon_named` an obvious place to leave from in stage 13.
   *Tests:* the existing inline tests moved with the code and stayed green — no new tests needed.
4. **Geometry (M10). DONE.** One `geom::Rect`; `tiles::Cell` and `blocks::Slot` are aliases of it; one
   `nearest`. *Test:* `tests/drag.rs`'s known-grid case for `slot_at`/`hit`/`inside`.
5. **Ordered (L1). DONE.** One generic `Ordered<T>`; `Tiles`/`Blocks`/`PillItems` are aliases.
   *Tests:* `ordered.rs`'s shared table test asserting `from_names`/`names` round-trips and `move_to`
   clamping for all three carriers, plus every carrier's own inline tests unchanged.
6. **Save actions (S15). DONE.** One `Action::SaveLayout(LayoutSection, Vec<String>)`; `LayoutSection`
   (already the carrier enum for `drag.rs`/`layout_page.rs`) grew `state_name()`. `layout_page.rs::save`
   is the one model-side entry point; `config::save_state` is now `pub` and is the only writer, called
   once from `uxivil-shell/src/actions.rs`.
   *Tests:* `tests/tiles_page.rs` and `tests/drag.rs` assert `SaveLayout(LayoutSection::…, _)` per drop
   and toggle.
7. **Loose fields (S17). DONE.** The eleven fields moved into their domain structs: `Radios`
   (`sw_wifi`/`sw_bt`/`sw_dnd`/`night`/`wifi_busy`/`bt_busy`), `Levels` (`peek_vol`/`vol_shown`),
   `Paging` (`list`), `ColorPick` (`colors`); `tile_columns` is gone in favour of `settings.cfg`.
   *Tests first:* `tests/settings.rs`'s `slow_motion_still_rescales_every_switch_when_the_speed_changes`
   (`anim_scale = 20`) — that is what the hand-rolled `rescale` loops used to guarantee.
8. **Animation banks (M6). DONE.** `motion::Bank<K, M>`; `Presences` rebuilt on it, plus all six
   Vec-of-pairs banks (`Drag.hover`/`Drag.pos`, `LayoutPage.sw`/`LayoutPage.pos`, `TileEdit.on`/
   `TileEdit.span`).
   *Tests first:* `presence.rs` inline tests extended to cover `rescale` mid-flight and re-arriving
   mid-fade; `motion/bank.rs` gained its own step/active/rescale/retire tests.
9. **Reorder engines (L2).** `LayoutRow` → `Item`; shared dispatch; `layout_page.rs` keeps only the
   1-D cursor. Needs stages 4, 5, 8.
   *Tests first:* the missing equivalence test — for every carrier, dragging it on the layout page and
   dragging it in the palette must leave the same `Ordered` state and emit the same save.
10. **Presence sync (M5).** Split `sync_presences` into per-domain methods; `Key::transient` drives
    `retire`. Easier after 9, which deletes six of the loops.
    *Tests first:* a continuity case that no presence key snaps when a domain's collection changes.
11. **Presence mirrors (M7).** `motion::Held<T>`; retire the six `*_seen` fields.
    *Tests first:* `tests/launcher.rs` must assert the grid keeps its last hits through the whole
    fade-out, not just that it is non-empty.
12. **Confirm (S14) and swipe (M12).** Two small model primitives plus their view helpers.
    *Tests first:* a clipboard-clear confirm test to match the existing reset-layout one.
13. **Icon resolution (M13), then the art cache (M8).** `apps::icon_for(names)` in core first, then one
    shell-side `Cache` with a stated cap replacing the seven thread-locals.
    *Tests first:* a core test that a path name, a theme name and a missing name resolve as they do
    today; assert the cache cap and `forget` in a `widgets/art.rs` inline test.
14. **Headers (M11).** `kit::screen` with a `Head` enum; five pages converge.
    *Tests first:* one `layout.rs` assertion per page that the header's top and side insets equal `PAD`.
15. **Bars (M9).** One canvas `Bar`; `Slider` keeps the ear guard.
    *Tests first:* pin `slider::press`/`drag` ear-guard behaviour in `widgets/slider.rs` inline tests.
16. **Rows (L3).** One `kit::rows::Row`. Late, because it touches every page and because stages 6, 13
    and 14 remove most of what each page's bespoke builder was doing.
    *Tests first:* the full even-spacing suite in `layout.rs` — every page, every edge, `== PAD`.
17. **Hover (L4).** One `HoverRows` + `Msg::Hover(Key, index, bool)` + `kit::reveal`. Needs 16.
    *Tests first:* a model test per hover surface asserting the reveal presence turns on and off.

## 4. Rules the code implies

- **Core services are `watch` channels of plain values.** Every `uxivil-core` service is
  `spawn() -> watch::Receiver<T>` with `T: Clone + Default + PartialEq`; `subs.rs::watch` suppresses
  `T::default()`. A service that needs steering takes a `watch::Receiver` of what is wanted.
- **`actions.rs` is the only bridge.** Nothing in `views/` may call a side-effecting `uxivil-core`
  function; it goes `Msg` → `Effect::Run(Action)` → `actions.rs`.
- **Alpha is a parameter, never ambient.** Every view function takes `a: f32` and multiplies it into
  every colour. Never read a global fade.
- **Presence gates, alpha composes.** `views::presence` is the one way a subtree appears or leaves;
  `views::compose(a, k)` is the one way the two multiply.
- **One `Msg` variant per user gesture, never per widget.** Nine hover messages is the smell this rule
  is meant to prevent.
- **Persisted state is a list of names, not indices.** `Ordered::names()` / `from_names()` is the file
  format for tiles, dashboard and island, so an unknown or removed name degrades instead of corrupting.
- **Every persisted file goes through `store`.** Atomic `.tmp` + rename, serialised per path, off the
  update thread. A raw `fs::write` to anything under `~/.config/uxivil` or `~/.local/state/uxivil` is a
  bug even when it looks like a one-shot.
- **Generation counters guard every delayed message.** `Effect::Timer` handlers take a `gen` and drop
  stale ones (`clip_clear_idle`, `reset_layout_idle`, `toast_hide`, `popup_expire`, `media_times_end`).
- **Views are pure functions of `&Model`.** No `RefCell` state in a view except an image cache keyed by
  a stable id, and any such cache must have a stated eviction policy.
