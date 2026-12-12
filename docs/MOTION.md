# Motion

Every duration is a base in ms, multiplied by `anim_scale` through `motion::dur`; every spring tau is a base
in seconds through `motion::tau`. `Anim` eases with `in_out`, `Switch` hands over with `fade_in`/`fade_out`
and shifts with `in_out`, `Chase` is an exponential spring. Every row below reverses from its current
progress.

A hand-over is not a cross-fade: the outgoing ink is `ink(1 - p/OUT_END)` and is gone by `OUT_END`
(0.45), the incoming is `ink((p - IN_START)/(1 - IN_START))` and starts at `IN_START` (0.55), so two
pages are never legible at once and the card resizes between them, over `SIZE_START`..`SIZE_END`.
`IN_START = 1 - OUT_END` keeps `fade_out(p) == fade_in(1 - p)`, which is what makes a reversal at any
point continuous in both layers. `ink` is quadratic, so text never floats in at a flat grey.
An in-place swap of a single line (`widgets::swap_alphas`) still cross-dissolves linearly.

## Transitions

| Transition | In | Out | Curve | Reversible test |
| --- | --- | --- | --- | --- |
| Island reveal / hide | 200 | 150 | `in_out` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Island slot (status ↔ peek) | 180 | 180 | `fade_in`/`fade_out` + `in_out` | `motion::tests::switch_back_mid_flight_reverses_instead_of_restarting` |
| Panel card unroll (height, and a `collapse_w` width squeeze centred on the rested card so it grows from the middle, `layout::tests::a_squeezed_card_keeps_the_centre_of_the_rested_card`) | 200 | 150 | `in_out` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Page ↔ page, page ↔ root | 200 | 200 | `fade_in`/`fade_out` + `in_out` | `motion::tests::switch_back_mid_flight_reverses_instead_of_restarting` |
| Launcher / calendar paging | 200 | 200 | `fade_in`/`fade_out` + `in_out` | `motion::tests::a_third_target_takes_over_without_an_alpha_jump` |
| Palette card (edit on/off) | 200 | 150 | `in_out`, ink `k²` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Row / tile / pill item presence | 140 | 140 | `in_out` | `motion::tests::an_entering_and_a_leaving_presence_sum_to_a_constant_width` |
| Launcher grid row (`Key::AppsRow`, one per row on the page; the card height stays monotonic because a leaving row and an arriving section share this curve) | 140 | 140 | `in_out` | `model::tests::launcher::the_search_row_arrives_on_the_same_curve_as_the_grid_row_it_replaces` |
| Launcher open-window / recent-file row (`Key::AppsWindow`, `Key::AppsFile`, one per row keyed by window address / file path; a row that stops or starts matching the query fades on its own instead of the whole section cutting, and the `AppsWindows`/`AppsFiles` section presence takes over only for the none↔some hand-over) | 140 | 140 | `in_out` | `model::tests::launcher::a_window_that_stops_matching_leaves_over_ticks_and_is_forgotten_at_k_zero` |
| Tile switch, tile on-state | 170 | 170 | `in_out` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Drag lift and hover cue (any item) | 140 | 140 | `in_out` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Slot outline after a drop (no fade in) | 0 | 200 | `in_out` | `model::tests::drag::the_slot_outline_is_there_the_moment_something_is_lifted_and_fades_out_after_it_lands` |
| Ghost morph cross-fade (full form out, glyph in) | ramp 0-0.5 of `f` | ramp 0.5-1 of `f` | `ramp` on the morph value, not on time | `model::tests::drag::the_morph_runs_from_the_full_form_in_the_card_to_the_icon_inside_the_palette` |
| Search field | 180 | 160 | `in_out` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Power confirm dialog | 200 | 150 | `in_out` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Toast | 200 | 160 | `in_out` | `model::tests::island::a_slowed_shell_holds_a_toast_longer_than_it_takes_to_fade_in` |
| Notification popup | 220 | 180 | `in_out` | `motion::tests::reversal_keeps_the_visual_value_continuous` |
| Theme / accent blend (every colour `theme.rs` draws) | 300 | 300 | `in_out` | `model::tests::settings::choosing_a_theme_or_accent_saves_and_blends_toward_the_exact_target_without_snapping` |

## Springs

| Spring | tau | Test |
| --- | --- | --- |
| Page scroll | 0.045 | `motion::tests::position_eases_toward_the_target` |
| Item reorder and drop settle (tile, block, island item), and the tile span that moves with it | 0.05 | `model::tests::drag::every_edge_of_a_tile_that_changes_slot_and_span_together_moves_on_one_curve` |
| Editor tile grid reshaping (every tile's cell and width on one glide, the grid's height beside it, the blocks around it carried along) | 0.05 | `sim::drag_lift_tests::nothing_in_the_grid_jumps_while_a_quick_action_is_carried_in_dropped_or_taken_back_at_the_top` |
| Ghost morph, full form to action icon | 0.06 | `model::tests::drag::the_morph_reverses_mid_flight_without_a_jump` |
| Layout page row reorder | 0.06 | `motion::tests::chase_converges_and_snaps_when_close` |
| Launcher page dot | 0.06 | `motion::tests::chase_converges_and_snaps_when_close` |
| Peek volume bar | 0.07 | `motion::tests::chase_converges_and_snaps_when_close` |
| System gauges (processor, memory, disk, temperature) gliding to each reading | 0.12 | `model::tests::shell::every_system_gauge_glides_one_way_to_its_reading_and_rests_exactly_on_it` |
| Notification / popup swipe settle | 0.05 | `motion::tests::chase_converges_and_snaps_when_close` |

## Holds

Scaled too, so nothing expires before it has finished arriving.

| Hold | ms |
| --- | --- |
| Island dwell before reveal | 140 |
| Island hide delay after close | 450 |
| Peek volume / layout / media | 2200 / 1800 / 3400 |
| Toast | 1600 |
| Destructive confirm (clipboard clear, layout reset) | 3000 |
| Notification popup | 5000 (min 1200, max 30000) |
| Palette admission stagger (spacing between newly-spare palette rows starting to arrive, so a whole section does not fade in on one curve) | 40 |

Guards: `model::tests::island::a_slowed_shell_holds_a_peek_longer_than_it_takes_the_island_to_arrive`,
`model::tests::island::the_island_dwell_and_hide_delays_follow_the_animation_scale`,
`model::tests::drag::several_tiles_becoming_spare_at_once_animate_in_on_a_cascade_not_all_together`,
`model::tests::drag::the_palette_admission_stagger_is_real_time_not_tick_count`,
`model::tests::drag::at_zero_motion_every_spare_cell_is_admitted_in_the_one_update_that_makes_it_spare`.

## Gestures

Input thresholds are **not** scaled: they are how the hand is read, not how the shell moves. At `anim_scale = 0`
a press must still be held for the full half second before it becomes an edit.

| Gesture | Threshold |
| --- | --- |
| Long press into edit mode | 500 ms (`drag::HOLD_MS`), cancelled by 6 px (`drag::HOLD_SLOP`) |
| Drag start slop | 6 px (`widgets::drag::SLOP`) |
| Page swipe | 120 px per page (`SWIPE_PX`) |
| Notification / popup throw | 56 px |

Guard: `model::tests::drag::the_long_press_is_a_gesture_so_it_keeps_its_own_clock_at_every_animation_scale`.
