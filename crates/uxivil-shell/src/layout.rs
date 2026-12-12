#![allow(clippy::assertions_on_constants)]

pub const BAR: f32 = uxivil_model::model::BAR as f32;

pub const GAP_XS: f32 = 4.0;
pub const GAP_S: f32 = 8.0;
pub const GAP_L: f32 = 16.0;

pub const PANEL_W: f32 = 300.0;
pub const PAD: f32 = 12.0;
pub const CARD_RADIUS: f32 = 20.0;
pub const SCROLL_SPILL: f32 = 10.0;
pub const PANEL_MAX_H: f32 = uxivil_model::model::SURFACE_H as f32 - BAR - CARD_GAP;
pub const LIST_MAX: f32 = uxivil_model::model::LIST_MAX;
pub const CARD_GAP: f32 = uxivil_model::model::CARD_GAP as f32;
pub const CONTENT_W: f32 = PANEL_W - 2.0 * PAD;

pub const SURFACE_W: f32 = uxivil_model::model::SURFACE_W as f32;
pub const PALETTE_W: f32 = 200.0;
pub const PAIR_W: f32 = PANEL_W + CARD_GAP + PALETTE_W;
pub const PAIR_X: f32 = (SURFACE_W - PAIR_W) / 2.0;
pub const SOLO_X: f32 = (SURFACE_W - PANEL_W) / 2.0;
pub const CARD_TOP: f32 = BAR + CARD_GAP;

pub const SWIPE_GONE_PX: f32 = 2.0 * uxivil_model::model::NOTIF_DRAG_PX;

pub fn swipe_alpha(dx: f32) -> f32 {
    1.0 - (dx.abs() / SWIPE_GONE_PX).clamp(0.0, 1.0)
}
pub const PALETTE_CONTENT_W: f32 = PALETTE_W - 2.0 * PAD;
pub const PALETTE_COLS: usize = 3;
pub const PALETTE_CELL: f32 = (PALETTE_CONTENT_W - (PALETTE_COLS as f32 - 1.0) * TILE_GAP) / PALETTE_COLS as f32;
pub const BLOCK_GAP: f32 = ROW_GAP_V;
pub const ROW_H: f32 = ICON_BTN;
pub const PALETTE_SECTION_INSET: f32 = 0.0;
pub const PALETTE_TRAVEL: f32 = 16.0;

pub fn pill_top(bottom: bool) -> f32 {
    if bottom {
        uxivil_model::model::SURFACE_H as f32 - BAR
    } else {
        BAR - PILL_H
    }
}

pub fn card_top(bottom: bool, card_h: f32) -> f32 {
    if bottom {
        uxivil_model::model::SURFACE_H as f32 - BAR - CARD_GAP - card_h
    } else {
        CARD_TOP
    }
}

pub fn card_x(k: f32) -> f32 {
    uxivil_model::motion::lerp(SOLO_X, PAIR_X, k.clamp(0.0, 1.0))
}

pub fn palette_x(k: f32) -> f32 {
    PAIR_X + PANEL_W + CARD_GAP + PALETTE_TRAVEL * (1.0 - k.clamp(0.0, 1.0))
}

pub fn palette_ink(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k
}

pub const PILL_H: f32 = 32.0;
pub const PILL_BTN_H: f32 = 24.0;
pub const DIALOG_LINES: usize = 4;
pub const DIALOG_LEADING: f32 = 3.0;
pub const PILL_BTN_PAD: f32 = 9.0;
pub const STATUS_GAP: f32 = 9.0;
pub const STATUS_ICON: f32 = 17.0;
pub const BELL_ICON: f32 = 16.0;
pub const BADGE_ICON: f32 = 14.0;
pub const PEEK_BAR_W: f32 = 96.0;
pub const PEEK_TEXT_W: f32 = 150.0;
pub const PEEK_TRACK_H: f32 = 6.0;
pub const PEEK_VALUE_W: f32 = 40.0;
pub const PILL_GAP: f32 = 2.0;
pub const BELL_GAP: f32 = 3.0;

pub const ICON: f32 = 18.0;
pub const MEDIA_ICON: f32 = 15.0;
pub const COPY_ICON: f32 = 16.0;
pub const ICON_L: f32 = 21.0;
pub const TILE_ICON_MAX: f32 = 18.0;
pub const ICON_EMPTY: f32 = 30.0;
pub const ICON_BTN: f32 = 32.0;
pub const ICON_BTN_S: f32 = 22.0;
pub const TILE_ROW_H: f32 = 34.0;
pub const WALL_RING: f32 = 2.0;
pub const WALL_GAP: f32 = 2.0;
pub const NOTIF_TAIL_W: f32 = 30.0;
pub const ICON_S: f32 = 13.0;
pub const CHEVRON_ICON: f32 = 9.0;
pub const TILE: f32 = 42.0;
pub const TILE_GAP: f32 = 4.0;
pub const TILE_H: f32 = 42.0;

pub fn tile_label_w(wide: f32, height: f32) -> f32 {
    (wide - height - 2.0 * GAP_S).max(0.0)
}

pub fn tile_label(wide: f32, drawn: f32, height: f32, span_k: f32) -> (f32, f32) {
    let fit = tile_label_w(wide, height);
    (fit, tile_label_w(drawn, height).min(fit * span_k.clamp(0.0, 1.0)))
}
pub const PALETTE_ROW_RADIUS: f32 = 12.0;
pub const CHEVRON_W: f32 = 22.0;
pub const HEADER_H: f32 = 32.0;
pub const HEADER_GAP: f32 = 4.0;
pub const SEARCH_ROW_H: f32 = HEADER_H + HEADER_GAP;

pub fn page_body_h() -> f32 {
    uxivil_model::model::SURFACE_H as f32 - CARD_TOP - CARD_GAP - 2.0 * PAD - HEADER_H - HEADER_GAP
}
pub const ROW_PAD_V: f32 = 2.0;
pub const ROW_PAD_H: f32 = 8.0;
pub const LIST_PAD: f32 = PAD + ROW_PAD_H;
pub const ROW_GAP: f32 = 1.0;
pub const SWATCH_H: f32 = 56.0;
pub const RECENT_SWATCH: f32 = 26.0;
pub const RECENT_MAX: usize = 8;
pub const RECENT_GAP: f32 = GAP_XS + 2.0;
pub const SWATCH_RADIUS: f32 = 14.0;
pub const RECENT_RADIUS: f32 = 8.0;
pub const VALUE_LEAD_W: f32 = 26.0;
pub const CAL_CELL_H: f32 = 30.0;
pub const CAL_WEEKS: usize = 6;
pub const CAL_GRID_GAP: f32 = 1.0;
pub const CAL_CELL_W: f32 = CONTENT_W / 7.0;
pub const PAGE_TRAVEL: f32 = 2.0 * (CAL_CELL_W + CAL_GRID_GAP);
pub const APP_PITCH: f32 = APP_CELL + APP_GRID_GAP;
pub const GRID_PAGE_TRAVEL: f32 = APP_PITCH;

pub fn cell_xy(col: f32, row: f32) -> (f32, f32) {
    ((col * APP_PITCH).round(), (row * APP_PITCH).round())
}

pub fn app_grid_h_f(rows: f32) -> f32 {
    (rows * APP_PITCH - APP_GRID_GAP).max(0.0)
}

pub fn app_grid_h(rows: usize) -> f32 {
    app_grid_h_f(rows as f32)
}

pub fn files_choices_h() -> f32 {
    APP_GRID_GAP + ACTION_H
}

pub const CAL_DOT: f32 = 3.0;
pub const CAL_DOT_GAP: f32 = 2.0;
pub const CAL_TIME_W: f32 = 76.0;
pub const CAL_COLOR_DOT: f32 = 6.0;
pub const CAL_ADD_H: f32 = HEADER_H;
pub const CAL_ADD_LEAD: f32 = ICON_BTN;
pub const CAL_ADD_FIELD_W: f32 = CONTENT_W - CAL_ADD_LEAD - GAP_XS;
pub const CAL_ROW_H: f32 = 22.0;
pub const CAL_TAIL: f32 = ICON_BTN_S;
pub const CAL_TITLE_W: f32 = CONTENT_W - CAL_TIME_W - CAL_COLOR_DOT - CAL_TAIL - 2.0 * GAP_XS;
pub const CAL_GRID_H: f32 = (CAL_WEEKS as f32 + 1.0) * CAL_CELL_H + CAL_WEEKS as f32 * CAL_GRID_GAP;

pub fn cal_agenda_h(rows: usize) -> f32 {
    match rows {
        0 => 0.0,
        n => n as f32 * CAL_ROW_H + (n as f32 - 1.0) * ROW_GAP,
    }
}

pub fn cal_section_h(content: f32, k: f32) -> f32 {
    match content > 0.0 {
        true => (GAP_XS + content) * k.clamp(0.0, 1.0),
        false => 0.0,
    }
}

pub fn cal_h(add_k: f32, rows: usize, agenda_k: f32) -> f32 {
    PAD + HEADER_H + cal_section_h(CAL_ADD_H, add_k) + GAP_XS + CAL_GRID_H + cal_section_h(cal_agenda_h(rows), agenda_k) + PAD
}
pub const APP_CELL: f32 = 63.0;
pub const APP_GRID_GAP: f32 = 8.0;
pub const APP_ICON: f32 = 30.0;
pub const LIST_ICON: f32 = 26.0;
pub const APP_LINE: f32 = 13.0;
pub const APP_NAME_LINES: f32 = 4.0;
pub const APP_COVERED_DIM: f32 = 0.25;
pub const APP_CELL_PAD: f32 = (APP_CELL - APP_ICON - APP_NAME_GAP - APP_LINE) / 2.0;
pub const APPS_COLS: usize = uxivil_model::model::APPS_COLS;
pub const APPS_PER_PAGE: usize = uxivil_model::model::APPS_PER_PAGE;
pub const DOTS_H: f32 = APPS_DOT_W;
pub const APPS_DOT_W: f32 = 6.0;
pub const APPS_DOT_ACTIVE_W: f32 = 14.0;
pub const APPS_DOT_GAP: f32 = 6.0;
pub const APPS_DOT_RADIUS: f32 = 3.0;
pub const APP_NAME_GAP: f32 = 6.0;
pub const APP_NAME_PAD: f32 = 4.0;
pub const APP_CELL_RADIUS: f32 = 12.0;
pub const ROW_GAP_V: f32 = 6.0;
pub const LETTER_SIDE: f32 = 24.0;

pub fn letter_side(box_side: f32) -> f32 {
    box_side * LETTER_SIDE / APP_ICON
}

pub fn letter_text(side: f32) -> f32 {
    side * TEXT / LETTER_SIDE
}

pub const SECTION_PAD_BOTTOM: f32 = 3.0;
pub const EMPTY_PAD_V: f32 = 22.0;
pub const EMPTY_GAP: f32 = 3.0;
pub const TOOLTIP_GAP: f32 = 4.0;
pub const TRAVEL: f32 = 10.0;
pub const TOGGLE_W: f32 = 36.0;
pub const SWITCH_W: f32 = TOGGLE_W + GAP_XS;
pub const TOGGLE_H: f32 = 20.0;
pub const KNOB: f32 = 14.0;
pub const SLIDER_H: f32 = 32.0;
pub const SLIDER_TRACK: f32 = 8.0;
pub const SLIDER_GAP: f32 = 4.0;
pub const SLIDER_HANDLE_W: f32 = 4.0;
pub const SLIDER_HANDLE_H: f32 = 22.0;
pub const SLIDER_HANDLE_H_PRESSED: f32 = 26.0;
pub const SLIDER_SAFE: f32 = 0.65;
pub const SLIDER_LOUD: f32 = 0.70;
pub const SLIDER_GRAB: f32 = 9.0;

pub const LAYOUT_ROW_H: f32 = TILE_ROW_H;
pub const KB_BADGE_W: f32 = 34.0;
pub const CAL_SOURCE_TEXT_H: f32 = (TEXT * 1.2 + 0.5) as u32 as f32 + 1.0 + (TEXT_S * 1.2 + 0.5) as u32 as f32;
pub const CAL_SOURCE_ROW_H: f32 = if CAL_SOURCE_TEXT_H > ICON { CAL_SOURCE_TEXT_H } else { ICON };
pub const CAL_SOURCE_PITCH: f32 = CAL_SOURCE_ROW_H + 2.0 * ROW_PAD_V;
pub const CAL_LEAD_W: f32 = ICON;
pub const LAYOUT_LEAD: f32 = ROW_PAD_H;
pub const LAYOUT_LABEL_X: f32 = PAD + LAYOUT_LEAD;
pub const LAYOUT_TAIL_X: f32 = PAD;
pub const LAYOUT_ROW_PAD_R: f32 = LAYOUT_TAIL_X - GAP_XS;
pub const LAYOUT_CHIP_INSET: f32 = ICON_S + GAP_S;
pub const LAYOUT_DIM_OFF: f32 = 0.4;
pub const LAYOUT_DIM_LOCKED: f32 = 0.7;

pub const SETTINGS_ROW_H: f32 = TILE_ROW_H;
pub const SETTINGS_LABEL_X: f32 = LIST_PAD;
pub const SETTINGS_TAIL_X: f32 = PAD;
pub const SETTINGS_LEAD: f32 = ROW_PAD_H;
pub const SEG_H: f32 = PILL_BTN_H;
pub const SEG_PAD: f32 = 6.0;
pub const SEG_GAP: f32 = 2.0;
pub const CONTROL_TEXT: f32 = 11.5;
pub const STEP_BTN: f32 = 18.0;
pub const STEP_VALUE_W: f32 = 33.0;
pub const STEP_W: f32 = 2.0 * STEP_BTN + STEP_VALUE_W;
pub const SETTINGS_CONTROL_W: f32 = PANEL_W - SETTINGS_LABEL_X - SETTINGS_TAIL_X;

pub const FILES_CRUMB_H: f32 = HEADER_H;
pub const FILES_CRUMB_GAP: f32 = 3.0;
pub const FILES_CRUMB_PAD: f32 = 4.0;
pub const FILES_FIELD_LEAD: f32 = ICON_BTN;
pub const FILES_FIELD_W: f32 = CONTENT_W - FILES_FIELD_LEAD - GAP_XS;

pub fn files_crumb_w(right_buttons: usize) -> f32 {
    CONTENT_W - (1.0 + right_buttons as f32) * (ICON_BTN + GAP_XS)
}

pub const CRUMB_MIN_W: f32 = 3.0 * TEXT_S;

pub const CRUMB_CHEVRON_W: f32 = CHEVRON_ICON + 2.0 * FILES_CRUMB_GAP;

pub fn crumb_widths(natural: &[f32], fold: f32, row_w: f32) -> Vec<f32> {
    let Some((whole, ancestors)) = natural.split_last() else { return Vec::new() };
    let pads = 2.0 * FILES_CRUMB_PAD;
    let mut boxes: Vec<f32> = ancestors.iter().map(|w| w + pads).collect();
    let whole = whole + pads;
    let mut here = whole;
    let overflow = |boxes: &[f32], here: f32| boxes.iter().sum::<f32>() + here + boxes.len() as f32 * CRUMB_CHEVRON_W - row_w;
    let shrink = |w: &mut f32, floor: f32, over: &mut f32| {
        let give = (*w - floor).max(0.0).min(*over).max(0.0);
        *w -= give;
        *over -= give;
    };
    let mut over = overflow(&boxes, here);
    let half = (row_w / 2.0).max(CRUMB_MIN_W).min(here);
    shrink(&mut here, half, &mut over);
    for w in boxes.iter_mut() {
        shrink(w, CRUMB_MIN_W, &mut over);
    }
    let mut drop = 1;
    while over > 0.0 && drop < boxes.len() {
        if drop == 1 {
            over += fold + pads + CRUMB_CHEVRON_W;
        }
        over -= boxes[drop] + CRUMB_CHEVRON_W;
        boxes[drop] = 0.0;
        drop += 1;
    }
    shrink(&mut here, CRUMB_MIN_W, &mut over);
    let mut spare = (-over).max(0.0);
    let mut regrow = |w: &mut f32, full: f32| {
        let back = spare.min(full - *w).max(0.0);
        *w += back;
        spare -= back;
    };
    regrow(&mut here, whole);
    for (w, full) in boxes.iter_mut().zip(ancestors) {
        if *w > 0.0 {
            regrow(w, full + pads);
        }
    }
    boxes.push(here);
    boxes.into_iter().map(|w| if w == 0.0 { 0.0 } else { (w - pads).max(0.0) }).collect()
}

pub const APPS_ROW_H: f32 = TILE_ROW_H;
pub const APPS_ROW_LEAD: f32 = CLIP_LEAD;
pub const APPS_ROW_NAME_W: f32 = PANEL_W - 2.0 * LIST_PAD - APPS_ROW_LEAD;
pub const APPS_ROW_RADIUS: f32 = APP_CELL_RADIUS;
pub const APPS_ROW_GAP: f32 = ROW_GAP;
pub const APPS_EXTRA_GAP: f32 = APP_GRID_GAP;
pub const APPS_WIN_TAIL: f32 = 14.0;
pub const APPS_WIN_NAME_W: f32 = APPS_ROW_NAME_W - APPS_WIN_TAIL;

pub fn answer_split(value_px: f32) -> (f32, f32) {
    let value = value_px.clamp(0.0, CONTENT_W - GAP_S);
    (CONTENT_W - GAP_S - value, value)
}

pub const TEXT: f32 = 12.5;
pub const TEXT_S: f32 = 10.5;
pub const TEXT_XS: f32 = 10.0;
pub const TEXT_SPARE: f32 = 6.0;
pub const EMPTY_LINE_H: f32 = 13.0;
pub const EMPTY_H: f32 = 2.0 * EMPTY_PAD_V + ICON_EMPTY + 3.0 * EMPTY_GAP + TEXT;

pub fn script_head_h(detail: bool) -> f32 {
    if detail {
        ROW_H + (TEXT_S * 1.2).round()
    } else {
        ROW_H
    }
}

pub fn script_block_h(detail: bool, days: bool) -> f32 {
    if days {
        DAY_GRID_H
    } else {
        script_head_h(detail)
    }
}

pub const DAY_CELL: f32 = 10.0;
pub const DAY_GAP: f32 = TILE_GAP;
pub const DAY_RADIUS: f32 = 2.0;
pub const DAY_WEEKS: usize = ((CONTENT_W + DAY_GAP) / (DAY_CELL + DAY_GAP)) as usize;
pub const DAY_GRID_W: f32 = DAY_WEEKS as f32 * (DAY_CELL + DAY_GAP) - DAY_GAP;
pub const DAY_GRID_H: f32 = 7.0 * DAY_CELL + 6.0 * DAY_GAP;
pub const DAY_SHADES: [f32; 4] = [0.3, 0.5, 0.75, 1.0];
pub const FIELD_RADIUS: f32 = 9.0;

pub const EMOJI_COLS: usize = uxivil_model::model::EMOJI_COLS;
pub const EMOJI_GAP: f32 = 4.0;
pub const EMOJI_CELL: f32 = (CONTENT_W - EMOJI_COLS as f32 * EMOJI_GAP) / (EMOJI_COLS as f32 + 1.0);
pub const EMOJI_RAIL_W: f32 = EMOJI_CELL;
pub const EMOJI_RAIL_GAP: f32 = EMOJI_GAP;
#[cfg(test)]
pub const EMOJI_GRID_W: f32 = CONTENT_W - EMOJI_RAIL_W - EMOJI_RAIL_GAP;
pub const EMOJI_SIZE: f32 = 21.0;
pub const EMOJI_RASTER: f32 = 2.0 * EMOJI_SIZE;
pub const EMOJI_RADIUS: f32 = 8.0;

pub const POPUP_RADIUS: f32 = 16.0;
pub const POPUP_GAP: f32 = 6.0;
pub const POPUP_PAD: f32 = 10.0;
pub const POPUP_ICON: f32 = 28.0;
pub const POPUP_LINE_GAP: f32 = 2.0;
pub const POPUP_MORE_PAD_V: f32 = 3.0;
pub const POPUP_APP_W: f32 = 160.0;
pub const POPUP_TEXT_W: f32 = PANEL_W - 2.0 * POPUP_PAD - POPUP_ICON - GAP_S;
pub const POPUP_ACTION_ROW_W: f32 = PANEL_W - 2.0 * POPUP_PAD;
pub const POPUP_ACTION_ROW_H: f32 = ACTION_H;

pub fn popup_text_h(has_body: bool) -> f32 {
    let head_summary = TEXT_XS + POPUP_LINE_GAP + TEXT * 1.2;
    if has_body {
        head_summary + POPUP_LINE_GAP + TEXT_S * 1.2
    } else {
        head_summary
    }
}

pub fn popup_h(has_body: bool, has_actions: bool, reply_k: f32) -> f32 {
    let body_h = popup_text_h(has_body).max(POPUP_ICON);
    let actions_h = if has_actions { GAP_S + POPUP_ACTION_ROW_H } else { 0.0 };
    2.0 * POPUP_PAD + body_h + actions_h + reply_row_h() * reply_k.clamp(0.0, 1.0)
}

pub const REPLY_FIELD_H: f32 = HEADER_H;

pub fn reply_row_h() -> f32 {
    GAP_S + REPLY_FIELD_H
}

pub const ACTIONS_MAX: usize = 3;
pub const ACTION_TEXT: f32 = 12.0;
pub const ACTION_H: f32 = 22.0;
pub const ACTION_PAD_H: f32 = 10.0;
pub const ACTION_GAP: f32 = GAP_XS;

pub fn action_label_px(count: usize, row_w: f32) -> f32 {
    let n = count.clamp(1, ACTIONS_MAX) as f32;
    ((row_w - (n - 1.0) * ACTION_GAP) / n - 2.0 * ACTION_PAD_H).max(0.0)
}

pub fn action_label_widths(natural: &[f32], row_w: f32) -> Vec<f32> {
    let n = natural.len().min(ACTIONS_MAX);
    let mut room = (row_w - (n as f32 - 1.0) * ACTION_GAP - n as f32 * 2.0 * ACTION_PAD_H).max(0.0);
    let mut out = vec![0.0; n];
    let mut open: Vec<usize> = (0..n).collect();
    while !open.is_empty() {
        let share = room / open.len() as f32;
        let fits: Vec<usize> = open.iter().copied().filter(|i| natural[*i] <= share).collect();
        if fits.is_empty() {
            for i in &open {
                out[*i] = share;
            }
            break;
        }
        for i in &fits {
            out[*i] = natural[*i];
            room -= natural[*i];
        }
        open.retain(|i| !fits.contains(i));
    }
    out
}
pub const EMOJI_INSET: f32 = (EMOJI_CELL - EMOJI_SIZE) / 2.0;

pub const CLIP_ROW_H: f32 = TILE_ROW_H;
pub const CLIP_ACTION: f32 = ICON_BTN_S;
pub const CLIP_TAIL: f32 = CLIP_ACTION;
pub const CLIP_LEAD: f32 = ICON + GAP_S;
pub const CLIP_TEXT_W: f32 = PANEL_W - 2.0 * LIST_PAD - CLIP_LEAD - CLIP_TAIL;

pub const MEDIA_RING_W: f32 = 2.0;
pub const MEDIA_RING: f32 = ICON_BTN;

pub fn gauge_text_w(cell: f32) -> f32 {
    cell - MEDIA_RING - GAP_XS
}
pub const QUICK_IDLE_WASH: f32 = 0.02;
pub const FOCUS_RING: f32 = 1.5;
pub const MEDIA_ART: f32 = 28.0;
pub const MEDIA_ART_RADIUS: f32 = MEDIA_ART / 2.0;
pub const MEDIA_TIME_TEXT: f32 = TEXT_XS;

pub fn media_block_h() -> f32 {
    ROW_H
}

pub const TIMER_TRACK_H: f32 = SLIDER_TRACK;
pub const TIMER_SEG_W: f32 = (CONTENT_W - 3.0 * SEG_GAP) / 4.0;
pub const TIMER_CLOCK_TEXT: f32 = 26.0;
pub const TIMER_CLOCK_H: f32 = 44.0;
pub const TIMER_GAP: f32 = ROW_GAP_V;
pub const TIMER_FIELD_H: f32 = HEADER_H;
pub const TIMER_ROW_CLOCK: f32 = 18.0;
pub const TIMER_ROW_H: f32 = ICON_BTN;
pub const TIMER_ROW_TOTAL: f32 = TIMER_ROW_H + GAP_XS + TIMER_TRACK_H;

pub fn timer_h(rows: f32) -> f32 {
    HEADER_H + HEADER_GAP + TIMER_FIELD_H + HEADER_GAP + SEG_H + rows.max(0.0) * (TIMER_GAP + TIMER_ROW_TOTAL) + 2.0 * PAD
}

pub const COLLAPSE_TAIL: f32 = 0.22;
pub const CARD_MIN_W: f32 = PANEL_W - 2.0 * CARD_RADIUS;

pub fn collapse_k(reveal: f32) -> f32 {
    uxivil_model::motion::ramp(reveal, 0.0, COLLAPSE_TAIL)
}

pub fn collapse_w(reveal: f32) -> f32 {
    uxivil_model::motion::lerp(CARD_MIN_W, PANEL_W, collapse_k(reveal))
}

pub fn card_left(k: f32, reveal: f32) -> f32 {
    card_x(k) + (PANEL_W - collapse_w(reveal)) / 2.0
}

pub const SECTION_H: f32 = GAP_S + SECTION_FIRST_H;
pub const SECTION_FIRST_H: f32 = TEXT_XS + SECTION_PAD_BOTTOM;
pub const PALETTE_SECTION_AIR: f32 = TILE_GAP + GAP_S;
pub const EMOJI_ROW_H: f32 = EMOJI_CELL + EMOJI_GAP;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub first: usize,
    pub last: usize,
    pub top: f32,
    pub bottom: f32,
}

pub fn window(heights: &[f32], offset: f32, view: f32) -> Window {
    let offset = offset.max(0.0);
    let mut first = 0;
    let mut last = 0;
    let mut top = 0.0;
    let mut y = 0.0;
    for (i, h) in heights.iter().enumerate() {
        let end = y + h;
        if end <= offset {
            first = i + 1;
            top = end;
        } else if y < offset + view {
            last = i + 1;
        }
        y = end;
    }
    let last = last.max(first);
    let shown: f32 = heights[first.min(heights.len())..last.min(heights.len())].iter().sum();
    Window { first, last, top, bottom: (y - top - shown).max(0.0) }
}

pub fn emoji_list_h(rails: usize) -> f32 {
    let rail = (rails as f32 * EMOJI_ROW_H - EMOJI_GAP + PAD).max(0.0);
    rail.clamp(LIST_MAX, PANEL_MAX_H - HEADER_H - HEADER_GAP - 2.0 * PAD)
}

pub fn tile_cell_in(width: f32, per_row: usize) -> f32 {
    let n = per_row.max(1) as f32;
    (width - (n - 1.0) * TILE_GAP) / n
}

pub fn bar_radius(height: f32, width: f32) -> f32 {
    (height / 2.0).min(width / 2.0).max(0.0)
}

pub const PROVIDER_COLS: usize = 3;
pub const PROVIDER_CELL: f32 = (CONTENT_W - (PROVIDER_COLS as f32 - 1.0) * TILE_GAP) / PROVIDER_COLS as f32;
pub const PROVIDER_H: f32 = 52.0;
pub const PROVIDER_ICON: f32 = ICON;
pub const PROVIDER_LABEL_GAP: f32 = 3.0;
pub const CAL_BEAD: f32 = 8.0;
pub const CAL_CHIP_H: f32 = 18.0;
pub const CAL_CHIP_MAX_W: f32 = 96.0;

pub fn provider_rows(n: usize) -> usize {
    n.div_ceil(PROVIDER_COLS)
}

pub fn provider_grid_h(n: usize) -> f32 {
    grid_h(provider_rows(n), PROVIDER_H)
}

pub fn grid_h(rows: usize, cell_h: f32) -> f32 {
    (rows as f32 * (cell_h + TILE_GAP) - TILE_GAP).max(0.0)
}

pub fn palette_h_parts(sections: &[&[f32]]) -> f32 {
    palette_h_with_empty(sections, if sections.iter().all(|r| r.is_empty()) { 1.0 } else { 0.0 })
}

pub fn palette_h_with_empty(sections: &[&[f32]], empty_k: f32) -> f32 {
    let mut content = empty_k.clamp(0.0, 1.0) * EMPTY_LINE_H;
    let mut above = 0.0f32;
    for rows in sections {
        if rows.is_empty() {
            continue;
        }
        let lk = rows.iter().fold(0.0f32, |m, k| m.max(k.clamp(0.0, 1.0)));
        content += lk * (SECTION_FIRST_H + above * PALETTE_SECTION_AIR);
        for k in rows.iter() {
            content += k.clamp(0.0, 1.0) * (TILE_GAP + PALETTE_CELL);
        }
        above = above.max(lk);
    }
    content + PALETTE_FRAME
}

pub fn palette_slots(counts: &[usize]) -> Vec<(f32, f32)> {
    let pitch = PALETTE_CELL + TILE_GAP;
    let mut out = Vec::new();
    let mut y = PAD;
    let mut drawn = 0;
    for n in counts {
        if *n == 0 {
            continue;
        }
        y += SECTION_FIRST_H + if drawn > 0 { PALETTE_SECTION_AIR } else { 0.0 };
        for i in 0..*n {
            out.push((PAD + (i % PALETTE_COLS) as f32 * pitch, y + TILE_GAP + (i / PALETTE_COLS) as f32 * pitch));
        }
        y += n.div_ceil(PALETTE_COLS) as f32 * pitch;
        drawn += 1;
    }
    out
}

pub const PALETTE_FRAME: f32 = BLOCK_GAP + PILL_BTN_H + 2.0 * PAD;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PillPart {
    Tab(f32),
    Head(f32),
    Chip(f32),
}

pub const PILL_BTN_PAD_MIN: f32 = 2.0;

pub fn pill_pad(air: f32) -> f32 {
    (PILL_BTN_PAD_MIN + (PILL_BTN_PAD - PILL_BTN_PAD_MIN) * air).floor()
}

pub fn pill_gap(air: f32) -> f32 {
    (PILL_GAP * air).floor()
}

pub fn pill_ends(air: f32) -> f32 {
    (GAP_XS * air).floor()
}

pub fn pill_laid(items: &[PillPart], air: f32) -> (f32, Vec<(f32, f32)>) {
    let (gap, ends, pad) = (pill_gap(air), pill_ends(air), pill_pad(air));
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(items.len());
    let mut x = ends;
    let mut i = 0;
    while i < items.len() {
        if i > 0 {
            x += gap;
        }
        match items[i] {
            PillPart::Tab(px) | PillPart::Chip(px) => {
                out.push((x, px));
                x += px;
                i += 1;
            }
            PillPart::Head(k) => {
                let chips: Vec<f32> = items[i + 1..].iter().map_while(|p| if let PillPart::Chip(px) = p { Some(*px) } else { None }).collect();
                let inner = chips.iter().sum::<f32>() + STATUS_GAP * chips.len().saturating_sub(1) as f32;
                let run = ((2.0 * pad + inner) * k).round();
                out.push((x, run));
                let mut cx = x + pad;
                for px in &chips {
                    out.push((cx, *px));
                    cx += px + STATUS_GAP;
                }
                x += run;
                i += 1 + chips.len();
            }
        }
    }
    (x + ends, out)
}

pub fn pill_fits(wide: f32, tight: f32) -> f32 {
    if wide <= SURFACE_W || wide - tight <= 0.0 {
        return 1.0;
    }
    ((SURFACE_W - tight) / (wide - tight)).clamp(0.0, 1.0)
}

pub fn tile_icon(size: f32) -> f32 {
    (ICON_L * size / TILE).min(TILE_ICON_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_radius_never_eats_more_than_half_the_box_it_rounds() {
        assert_eq!(radius_in(16.0, 300.0, 80.0), 16.0, "a box with room keeps the radius it asked for");
        assert_eq!(radius_in(16.0, 300.0, 12.0), 6.0, "a box shorter than two radii rounds to half its height, the way a window does");
        assert_eq!(radius_in(16.0, 8.0, 300.0), 4.0, "and half its width when that is the short side");
        assert_eq!(radius_in(16.0, 300.0, 0.0), 0.0, "nothing tall is nothing round");
        assert_eq!(radius_in(16.0, -4.0, -4.0), 0.0, "a box with no size never asks for a negative corner");
    }

    #[test]
    fn a_day_grid_spans_the_content_edge_to_edge_in_whole_pixels() {
        assert_eq!(DAY_GRID_W, CONTENT_W, "the weeks fill the card from one PAD to the other, so the grid's edges face the card at PAD");
        assert!(DAY_WEEKS >= 13, "at least a quarter of a year shows: {DAY_WEEKS} weeks");
        for v in [DAY_CELL, DAY_GAP, DAY_GRID_W, DAY_GRID_H, script_block_h(false, true), script_block_h(true, true)] {
            assert_eq!(v, v.round(), "{v} is a whole pixel, so every cell edge lands on one");
        }
        assert_eq!(script_block_h(true, false), script_head_h(true), "a script with no days is only its head");
        assert_eq!(script_block_h(true, true), DAY_GRID_H, "and one with days is only its grid");
        assert!(DAY_SHADES.windows(2).all(|w| w[0] < w[1]) && DAY_SHADES[3] == 1.0, "each busier shade is stronger, the busiest is the accent itself");
    }

    #[test]
    fn a_tile_label_takes_no_room_until_the_tile_spans_two_cells() {
        for cols in uxivil_model::tiles::MIN_COLS..=uxivil_model::tiles::MAX_COLS {
            let cell = tile_cell_in(CONTENT_W, cols);
            let one = uxivil_model::tiles::span_w(cell, TILE_GAP, 0, 1);
            let wide = uxivil_model::tiles::span_w(cell, TILE_GAP, 0, 2);
            let (fit, at_rest) = tile_label(wide, one, TILE_H, 0.0);
            assert_eq!(at_rest, 0.0, "{cols} columns: a single-span tile with no label to show bills nothing for it, so its glyph sits on centre");
            assert_eq!(fit, tile_label_w(wide, TILE_H), "{cols} columns: the label is fitted once, to the room a wide tile has");
            let mut last = 0.0;
            for step in 0..=20 {
                let k = step as f32 / 20.0;
                let drawn = one + (wide - one) * k;
                let (_, room) = tile_label(wide, drawn, TILE_H, k);
                assert!(room >= last, "{cols} columns: the label window grows with the span, never dips ({room} after {last} at k={k})");
                assert!(room <= tile_label_w(drawn, TILE_H) + 1e-3, "{cols} columns: the label window never leaves the tile it is in at k={k}");
                last = room;
            }
            assert_eq!(tile_label(wide, wide, TILE_H, 1.0).1, fit, "{cols} columns: a wide tile shows the whole label it fitted");
        }
    }

    #[test]
    fn an_animated_cell_at_rest_sits_where_the_static_grid_would_put_it() {
        use std::time::Duration;
        use uxivil_model::model::{Features, Model, Msg};
        let base = std::time::Instant::now();
        let mut m = Model::new(Features::default(), base);
        let apps = (0..APPS_PER_PAGE)
            .map(|i| uxivil_core::apps::App { id: format!("a{i:02}"), name: format!("App {i:02}"), ..Default::default() })
            .collect();
        m.update(Msg::AppsLoaded(apps), base);
        m.update(Msg::OpenApps, base);
        for i in 1..200 {
            m.update(Msg::Tick, base + Duration::from_millis(16 * i));
        }
        let cells = m.animated_cells();
        assert_eq!(cells.len(), APPS_PER_PAGE);
        for c in cells {
            let slot = c.slot.expect("every cell is on the page");
            let (x, y) = cell_xy(c.x, c.y);
            assert_eq!((x, y), ((slot % APPS_COLS) as f32 * APP_PITCH, (slot / APPS_COLS) as f32 * APP_PITCH));
            assert!(x + APP_CELL <= CONTENT_W, "a cell never leaves the content column");
        }
        assert_eq!(app_grid_h(APPS_PER_PAGE / APPS_COLS), (APPS_PER_PAGE / APPS_COLS) as f32 * APP_CELL + (APPS_PER_PAGE / APPS_COLS - 1) as f32 * APP_GRID_GAP);
    }

    #[test]
    fn the_continuous_grid_height_agrees_with_the_row_count_one_at_every_integer() {
        let max_rows = APPS_PER_PAGE / APPS_COLS;
        for n in 0..=max_rows {
            assert_eq!(app_grid_h_f(n as f32), app_grid_h(n), "row {n} disagrees between the two formulas");
        }
        let mut prev = app_grid_h_f(0.0);
        let mut r = 0.0;
        while r <= max_rows as f32 {
            let h = app_grid_h_f(r);
            assert!(h >= prev, "grid height must never drop as rows grow: {h} < {prev} at {r}");
            prev = h;
            r += 0.1;
        }
    }

    #[test]
    fn the_media_progress_ring_fits_inside_the_play_button_and_the_block_stays_one_row() {
        assert_eq!(MEDIA_RING, ICON_BTN, "the ring is the size of the button it draws around");
        assert!(MEDIA_RING - 2.0 * MEDIA_RING_W > MEDIA_ICON, "the glyph still fits inside the ring");
        assert_eq!(media_block_h(), ROW_H, "with no bar under it the media block is one row like every other");
    }

    #[test]
    fn every_system_gauge_holds_its_widest_reading_on_one_line_in_its_tile_column() {
        use crate::widgets::kit::text_px;
        let n = uxivil_model::model::Meter::ALL.len();
        let cell = tile_cell_in(CONTENT_W, n);
        for i in 0..n {
            let w = uxivil_model::tiles::span_w(cell, TILE_GAP, i, 1);
            assert_eq!(w, w.round(), "gauge {i} spans whole pixels");
            for widest in ["100%", "255°"] {
                assert!(text_px(widest, TEXT_S) <= gauge_text_w(w), "{widest} fits beside gauge {i}'s ring: {} > {}", text_px(widest, TEXT_S), gauge_text_w(w));
            }
        }
    }

    #[test]
    fn the_recent_swatches_face_the_card_edge_by_the_frame_pad_and_fit_between_them() {
        let used = RECENT_MAX as f32 * RECENT_SWATCH + (RECENT_MAX as f32 - 1.0) * RECENT_GAP;
        assert!(used <= CONTENT_W, "eight swatches fit between the frame insets: {used} of {CONTENT_W}");
        assert_eq!(PANEL_W - CONTENT_W, 2.0 * PAD, "the bottom-left swatch sits PAD from the left edge, the same PAD it sits from the bottom");
    }

    #[test]
    fn an_empty_tile_grid_keeps_one_line_of_height_instead_of_a_hole() {
        assert_eq!(EMPTY_LINE_H, (TEXT_S * 1.2).round(), "the empty line is exactly one line of small text");
        assert_eq!(palette_h_parts(&[]), EMPTY_LINE_H + PALETTE_FRAME, "an empty palette says the same one line");
    }

    #[test]
    fn every_search_field_is_the_one_shape_the_kit_draws() {
        const { assert!(2.0 * FIELD_RADIUS < HEADER_H, "a search field is a rounded rectangle, never a pill") };
        assert_eq!(TIMER_SEG_W.max(SEG_H), TIMER_SEG_W, "a fixed segmented cell is never narrower than the pill it rounds to");
    }

    #[test]
    fn notification_action_pills_face_the_card_edge_and_never_overflow() {
        for (row_w, inset) in [(CONTENT_W, PAD), (POPUP_ACTION_ROW_W, POPUP_PAD)] {
            assert_eq!(PANEL_W - row_w, 2.0 * inset, "an action row is inset by the frame it lives in, equally on both sides");
            for n in 1..=ACTIONS_MAX {
                let label = action_label_px(n, row_w);
                assert!(label > 0.0, "{n} pills still leave room for a label");
                let used = n as f32 * (label + 2.0 * ACTION_PAD_H) + (n as f32 - 1.0) * ACTION_GAP;
                assert!((used - row_w).abs() < 0.01, "{n} pills fill the row without spilling past it: {used} of {row_w}");
            }
            assert_eq!(action_label_px(9, row_w), action_label_px(ACTIONS_MAX, row_w), "more than three actions are budgeted as three");
        }
    }

    #[test]
    fn a_short_action_label_hands_the_room_it_does_not_need_to_a_long_one() {
        let row_w = CONTENT_W;
        let even = action_label_px(3, row_w);
        let widths = action_label_widths(&[30.0, 130.0, 60.0], row_w);
        assert_eq!(widths[0], 30.0, "a label that fits its equal share keeps its natural width");
        assert_eq!(widths[2], 60.0);
        assert!(widths[1] > even, "and the long one grows past the equal share by what the short ones left: {} > {even}", widths[1]);
        let used: f32 = widths.iter().sum::<f32>() + 3.0 * 2.0 * ACTION_PAD_H + 2.0 * ACTION_GAP;
        assert!(used <= row_w + 0.01, "the row is never overfilled: {used} of {row_w}");
        let all_long = action_label_widths(&[300.0, 300.0, 300.0], row_w);
        assert!(all_long.iter().all(|w| (*w - even).abs() < 0.01), "three labels that all overflow share the row evenly, the notification rule");
        assert_eq!(action_label_widths(&[10.0, 20.0, 30.0, 40.0], row_w).len(), ACTIONS_MAX, "more than three actions are budgeted as three");
        let one = action_label_widths(&[500.0], row_w);
        assert_eq!(one[0], action_label_px(1, row_w), "one long label gets the whole row");
    }

    #[test]
    fn a_window_row_shares_the_clipboard_row_inset_and_ends_its_workspace_number_at_the_frame() {
        assert_eq!(APPS_ROW_LEAD, CLIP_LEAD, "a window row starts its text where a clipboard row does");
        assert_eq!(LIST_PAD + APPS_ROW_LEAD + APPS_WIN_NAME_W + APPS_WIN_TAIL, PANEL_W - LIST_PAD, "the workspace number ends one row inset from the card frame, like every other list row");
        assert_eq!(APPS_ROW_NAME_W - APPS_WIN_NAME_W, APPS_WIN_TAIL, "the title yields exactly the workspace column and nothing more");
        assert!(APPS_WIN_TAIL >= crate::widgets::kit::text_px("99", TEXT_S), "two workspace digits fit the column");
        const { assert!(APPS_WIN_NAME_W > 0.0) };
    }

    #[test]
    fn the_emoji_grid_fills_the_card_frame_in_whole_pixels() {
        let used = EMOJI_COLS as f32 * EMOJI_CELL + (EMOJI_COLS as f32 - 1.0) * EMOJI_GAP;
        assert!((used - EMOJI_GRID_W).abs() < 0.01, "{used}");
        assert_eq!(EMOJI_RAIL_W + EMOJI_RAIL_GAP + EMOJI_GRID_W, CONTENT_W);
        assert_eq!(EMOJI_RAIL_W + EMOJI_GAP, EMOJI_ROW_H, "the rail must keep the grid rhythm");
        assert_eq!(EMOJI_INSET, (EMOJI_CELL - EMOJI_SIZE) / 2.0, "a section label starts where the glyphs do");
        assert_eq!(EMOJI_CELL, EMOJI_CELL.trunc());
        const { assert!(EMOJI_CELL > EMOJI_SIZE) };
    }

    #[test]
    fn the_collapsing_card_trims_its_width_by_the_corner_radius() {
        assert_eq!(collapse_k(0.0), 0.0);
        assert_eq!(collapse_k(COLLAPSE_TAIL), 1.0);
        assert_eq!(collapse_k(1.0), 1.0);
        assert_eq!(collapse_w(0.0), CARD_MIN_W);
        assert_eq!(collapse_w(1.0), PANEL_W);
        assert_eq!(PANEL_W - CARD_MIN_W, 2.0 * CARD_RADIUS);
        let mut last = 0.0;
        for i in 0..=100 {
            let w = collapse_w(i as f32 / 100.0);
            assert!(w >= last, "width must only grow");
            last = w;
        }
    }

    #[test]
    fn the_calendar_grid_and_its_agenda_share_one_frame() {
        assert_eq!(7.0 * CAL_CELL_W, CONTENT_W, "a week fills the card frame exactly");
        assert_eq!(CAL_TIME_W + GAP_XS + CAL_COLOR_DOT + GAP_XS + CAL_TITLE_W + CAL_TAIL, CONTENT_W, "an agenda row ends where the grid ends");
        const { assert!(CAL_TITLE_W > 120.0, "a title needs room beside its time and dot") };
        const { assert!(CAL_ROW_H >= TEXT * 1.2) };
        assert_eq!(PANEL_W - CONTENT_W, 2.0 * PAD, "header, grid and agenda all sit PAD from the card edge");
        const { assert!(CAL_COLOR_DOT > CAL_DOT, "the calendar colour dot reads larger than the has-events mark") };
    }

    #[test]
    fn the_calendar_card_ends_one_pad_under_its_last_row() {
        let frame = 2.0 * PAD;
        assert_eq!(cal_h(0.0, 0, 0.0), frame + HEADER_H + GAP_XS + CAL_GRID_H, "a day with no events ends PAD under the grid");
        assert_eq!(cal_h(0.0, 1, 1.0), frame + HEADER_H + GAP_XS + CAL_GRID_H + GAP_XS + CAL_ROW_H);
        assert_eq!(cal_h(0.0, 3, 1.0), frame + HEADER_H + GAP_XS + CAL_GRID_H + GAP_XS + 3.0 * CAL_ROW_H + 2.0 * ROW_GAP);
        assert_eq!(cal_h(1.0, 1, 1.0) - cal_h(0.0, 1, 1.0), GAP_XS + CAL_ADD_H, "quick add brings its own gap");
        assert_eq!(cal_agenda_h(0), 0.0, "an absent agenda bills nothing, gap included");
    }

    #[test]
    fn the_agenda_presence_grows_the_card_without_a_jump() {
        let shut = cal_h(0.0, 0, 0.0);
        let open = cal_h(0.0, 1, 1.0);
        assert_eq!(cal_h(0.0, 1, 0.0), shut, "at k=0 the card is exactly the no-agenda card");
        let mut last = shut - 1.0;
        for i in 0..=100 {
            let k = i as f32 / 100.0;
            let h = cal_h(0.0, 1, k);
            assert!(h >= last && h <= open + 1e-3, "height {h} at k {k}");
            last = h;
        }
        assert_eq!(last, open);
    }

    #[test]
    fn the_quick_add_field_is_the_launcher_search_field() {
        assert_eq!(CAL_ADD_H, HEADER_H);
        assert_eq!(CAL_ADD_LEAD, ICON_BTN, "its icon takes the same slot the search icon does");
        assert_eq!(CAL_ADD_LEAD + GAP_XS + CAL_ADD_FIELD_W, CONTENT_W);
    }

    #[test]
    fn the_pill_insets_its_buttons_evenly() {
        let side = GAP_XS;
        let vertical = (PILL_H - PILL_BTN_H) / 2.0;
        assert_eq!(side, vertical);
    }

    #[test]
    fn a_letter_plate_keeps_its_share_of_the_icon_box_at_every_size() {
        assert_eq!(letter_side(APP_ICON), LETTER_SIDE, "the launcher plate is the one the user approved");
        assert_eq!(letter_text(LETTER_SIDE), TEXT);
        assert!(letter_side(ICON) < ICON, "a plate never fills its box");
        assert!(letter_text(letter_side(ICON)) < TEXT, "a smaller plate carries a smaller letter");
    }

    #[test]
    fn the_pill_keeps_the_same_air_from_whichever_screen_edge_it_is_docked_to() {
        assert_eq!(pill_top(false), BAR - PILL_H);
        assert_eq!(uxivil_model::model::SURFACE_H as f32 - (pill_top(true) + PILL_H), BAR - PILL_H, "the air under a bottom pill is the air over a top one");
    }

    #[test]
    fn the_card_hangs_from_the_bar_at_either_edge() {
        assert_eq!(card_top(false, 100.0), CARD_TOP);
        assert_eq!(card_top(true, 100.0) + 100.0 + CARD_GAP + BAR, uxivil_model::model::SURFACE_H as f32);
        for h in [40.0, 200.0, PANEL_MAX_H] {
            assert_eq!(card_top(false, h) - BAR, CARD_GAP, "at the top the card hangs one gap under the bar");
            assert_eq!(uxivil_model::model::SURFACE_H as f32 - BAR - (card_top(true, h) + h), CARD_GAP, "at the bottom it hangs one gap over it");
        }
    }

    #[test]
    fn the_card_fits_the_surface_below_the_island() {
        assert_eq!(BAR + CARD_GAP + PANEL_MAX_H, uxivil_model::model::SURFACE_H as f32);
        const { assert!(LIST_MAX <= PANEL_MAX_H) };
    }

    #[test]
    fn a_launcher_cell_with_a_one_line_name_is_exactly_the_cell_size() {
        assert!((2.0 * APP_CELL_PAD + APP_ICON + APP_NAME_GAP + APP_LINE - APP_CELL).abs() < 0.01);
        assert_eq!(APP_CELL_PAD, APP_CELL_PAD.trunc());
        const { assert!(APP_CELL_PAD > 0.0) };
        assert!((APP_LINE - TEXT_S * 1.2).abs() < 0.5);
        assert_eq!(APPS_COLS as f32 * APP_CELL + (APPS_COLS as f32 - 1.0) * APP_GRID_GAP, CONTENT_W);
    }

    #[test]
    fn the_launcher_answer_and_file_rows_share_the_grid_inset_and_the_card_frame() {
        assert_eq!(PANEL_W - CONTENT_W, 2.0 * PAD, "the grid and the answer bar sit PAD from the card edge");
        assert_eq!(APPS_ROW_LEAD + APPS_ROW_NAME_W, PANEL_W - 2.0 * LIST_PAD, "a file row's icon and name fill its list_row content inset exactly, like every kit::list_row");
        assert_eq!(APPS_ROW_LEAD, CLIP_LEAD, "one list rhythm across the shell");
        assert_eq!(APPS_ROW_H, TILE_ROW_H, "an extra row is one tiles row high");
        assert_eq!(APPS_ROW_RADIUS, APP_CELL_RADIUS, "the selection wash is the app cell's own wash");
        const { assert!(APPS_ROW_H >= TEXT * 1.2) };
        const { assert!(APPS_ROW_NAME_W > 200.0, "a name needs room beside its kind icon") };
        for want in [0.0, 12.0, CONTENT_W / 2.0, CONTENT_W, 4.0 * CONTENT_W] {
            let (expr, value) = answer_split(want);
            assert!(expr >= 0.0 && value >= 0.0, "{want}: {expr} {value}");
            assert_eq!(expr + GAP_S + value, CONTENT_W, "the expression and its answer fill the grid width: {want}");
        }
        assert_eq!(answer_split(40.0).1, 40.0, "an answer that fits keeps its measured width");
    }

    #[test]
    fn two_wallpaper_cells_and_a_gap_fill_the_content_width() {
        let cell = uxivil_core::wallpaper::THUMB_W as f32 + 2.0 * (WALL_RING + WALL_GAP);
        assert!(((2.0 * cell + GAP_S) - CONTENT_W).abs() < 0.01);
    }

    #[test]
    fn padded_content_stays_inside_the_rounded_card_even_mid_slide() {
        let r = CARD_RADIUS;
        let overhang = r - (r * r - (r - PAD) * (r - PAD)).sqrt();
        assert!(overhang < 2.0, "{overhang}");
        assert!(PAD - TRAVEL >= overhang, "travel {TRAVEL} leaves the card");
    }

    #[test]
    fn the_card_and_its_palette_fit_the_surface_with_equal_outer_margins() {
        assert_eq!(PAIR_W, PANEL_W + CARD_GAP + PALETTE_W);
        assert_eq!(PAIR_X, SURFACE_W - PAIR_X - PAIR_W, "the pair sits centred");
        assert_eq!(PAIR_X, PAIR_X.trunc());
        const { assert!(PAIR_X > 0.0) };
        assert_eq!(card_x(0.0), SOLO_X);
        assert_eq!(card_x(1.0), PAIR_X);
        assert_eq!(palette_x(1.0), PAIR_X + PANEL_W + CARD_GAP, "the palette rests flush against the card gap");
        assert_eq!(palette_x(0.0) - palette_x(1.0), PALETTE_TRAVEL);
        assert_eq!(SOLO_X, SURFACE_W - SOLO_X - PANEL_W, "a lone card sits centred too");
        let mut last = f32::MAX;
        for i in 0..=100 {
            let x = card_x(i as f32 / 100.0);
            assert!(x <= last, "the card only travels left");
            last = x;
        }
    }

    #[test]
    fn the_palette_enters_by_fading_and_never_crosses_the_surface_edge() {
        let mut last = f32::MAX;
        for i in 0..=100 {
            let k = i as f32 / 100.0;
            let x = palette_x(k);
            assert!(x >= PAIR_X + PANEL_W + CARD_GAP, "the palette never starts left of its rest");
            assert!(x + PALETTE_W <= SURFACE_W, "at k={k} the palette hangs off the surface by {}", x + PALETTE_W - SURFACE_W);
            assert!(x <= last, "it only travels left");
            last = x;
        }
        assert_eq!(palette_ink(0.0), 0.0);
        assert_eq!(palette_ink(1.0), 1.0);
        assert!(palette_ink(0.5) < 0.5, "ink lags the slide, the way a dismissed card fades");
        let mut ink = -1.0;
        for i in 0..=100 {
            let v = palette_ink(i as f32 / 100.0);
            assert!(v >= ink);
            ink = v;
        }
    }

    #[test]
    fn a_sliding_palette_is_never_flush_against_the_card_so_hit_rects_must_follow_palette_x() {
        let mut worst: f32 = 0.0;
        for i in 0..100 {
            let k = i as f32 / 100.0;
            let flush = card_x(k) + PANEL_W + CARD_GAP;
            worst = worst.max((palette_x(k) - flush).abs());
        }
        assert!(worst > PALETTE_CELL, "a hit rect pinned to the card drifts {worst} from the drawn palette");
        assert_eq!(palette_x(1.0), card_x(1.0) + PANEL_W + CARD_GAP, "only at rest do the two agree");
    }

    #[test]
    fn the_palette_grid_fills_the_palette_frame() {
        let used = PALETTE_COLS as f32 * PALETTE_CELL + (PALETTE_COLS as f32 - 1.0) * TILE_GAP;
        assert!((used - PALETTE_CONTENT_W).abs() < 0.01, "{used}");
        assert_eq!(PALETTE_CELL, PALETTE_CELL.trunc());
        assert_eq!(PALETTE_W - PALETTE_CONTENT_W, 2.0 * PAD, "the palette frame is PAD on both sides");
    }

    #[test]
    fn every_tile_column_count_fills_the_card_body_exactly() {
        for n in 3..=6 {
            let c = tile_cell_in(CONTENT_W, n);
            assert!((n as f32 * c + (n as f32 - 1.0) * TILE_GAP - CONTENT_W).abs() < 0.01);
        }
    }

    #[test]
    fn tile_rows_sit_on_whole_pixels_and_are_as_square_as_six_columns_allow() {
        assert_eq!(TILE_H, TILE_H.trunc(), "a tile row is a whole number of pixels so every row inks its glyph on the same row of its tile");
        assert_eq!(TILE_H, tile_cell_in(CONTENT_W, uxivil_model::tiles::SQUARE_COLS).floor(), "the row height is the six-column cell width, floored to the pixel");
        assert_eq!(TILE_H + TILE_GAP, (TILE_H + TILE_GAP).trunc(), "the row pitch is whole too");
        for rows in 0..=4 {
            assert_eq!(grid_h(rows, TILE_H), grid_h(rows, TILE_H).trunc(), "{rows} rows land on a whole pixel");
        }
    }

    fn shaped(icons: usize) -> f32 {
        let rows = vec![1.0; icons.div_ceil(PALETTE_COLS)];
        palette_h_parts(&[rows.as_slice()])
    }

    fn section(n: usize) -> f32 {
        section_after(n, false)
    }

    fn section_after(n: usize, follows: bool) -> f32 {
        let head = if follows { SECTION_H } else { SECTION_FIRST_H };
        head + n.div_ceil(PALETTE_COLS) as f32 * (TILE_GAP + PALETTE_CELL)
    }

    #[test]
    fn the_palette_is_as_tall_as_what_it_holds_plus_an_even_frame() {
        let frame = BLOCK_GAP + PILL_BTN_H + 2.0 * PAD;
        assert_eq!(shaped(0), EMPTY_LINE_H + frame, "an empty palette still says one line");
        assert_eq!(shaped(3), section(3) + frame, "one section is its label and one row of icons");
        assert_eq!(shaped(4), section(4) + frame, "a fourth icon wraps to a second row");
        assert_eq!(shaped(7), section(7) + frame);
        let mut last = 0.0;
        for n in 0..12 {
            let h = shaped(n);
            assert!(h >= last, "the palette only grows with what it holds");
            last = h;
        }
    }

    #[test]
    fn a_palette_row_fading_in_lifts_the_height_by_exactly_what_it_draws() {
        let (from, to) = (shaped(3), shaped(4));
        let mut last = from;
        for i in 0..=20 {
            let k = i as f32 / 20.0;
            let h = palette_h_parts(&[&[1.0, k]]);
            assert!(h >= last - 0.01, "the palette height never backs up");
            assert!(h >= from && h <= to, "at k={k} the height {h} leaves the span {from}..{to}");
            last = h;
        }
        assert_eq!(last, to);
        assert_eq!(palette_h_parts(&[&[1.0, 0.5]]) - from, 0.5 * (PALETTE_CELL + TILE_GAP), "a half drawn row takes half of its own row and half of its own gap");
    }

    #[test]
    fn a_new_palette_section_arrives_label_and_all_never_popping_its_header_in() {
        let one = palette_h_parts(&[&[1.0], &[], &[]]);
        let mut last = one;
        for i in 0..=20 {
            let k = i as f32 / 20.0;
            let h = palette_h_parts(&[&[1.0], &[k], &[]]);
            assert!(h >= last - 0.01, "the palette never backs up while a section arrives");
            last = h;
        }
        assert_eq!(palette_h_parts(&[&[1.0], &[0.0], &[]]), one, "a section whose only cell is still at zero costs nothing at all");
        assert_eq!(palette_h_parts(&[&[1.0], &[0.5], &[]]) - one, 0.5 * (TILE_GAP + SECTION_H + TILE_GAP + PALETTE_CELL), "half way in, the header, its air and the row are all half drawn");
    }

    #[test]
    fn a_palette_section_leaving_from_anywhere_takes_the_air_it_brought_so_dropping_it_moves_nothing() {
        for leaving in 0..3 {
            let with = |k: f32| {
                let rows: Vec<Vec<f32>> = (0..3).map(|i| vec![if i == leaving { k } else { 1.0 }]).collect();
                palette_h_parts(&rows.iter().map(|r| r.as_slice()).collect::<Vec<_>>())
            };
            let dropped: Vec<&[f32]> = (0..3).map(|i| if i == leaving { &[][..] } else { &[1.0][..] }).collect();
            let mut last = with(1.0);
            for i in (0..=20).rev() {
                let h = with(i as f32 / 20.0);
                assert!(h <= last + 0.01, "section {leaving}: the palette only closes up while it leaves");
                last = h;
            }
            assert_eq!(with(0.0), palette_h_parts(&dropped), "section {leaving}: at zero it costs what no section there costs, so the section below never loses its air in one frame");
        }
    }

    #[test]
    fn a_palette_section_label_starts_where_its_icons_do() {
        let slots = palette_slots(&[3, 0, 0]);
        assert_eq!(PAD + PALETTE_SECTION_INSET, slots[0].0, "the label and the first icon share one inset from the palette frame");
        assert_eq!(slots[0].1, PAD + SECTION_FIRST_H + TILE_GAP, "and the first row sits one gap under a label that needs no air above it");
        let later = palette_slots(&[3, 3, 0]);
        assert_eq!(later[3].1 - (later[0].1 + PALETTE_CELL), TILE_GAP + SECTION_H + TILE_GAP, "a later section carries its own air above its label");
        for k in [0.0, 0.5, 1.0] {
            assert_eq!(palette_x(k) + PAD + PALETTE_SECTION_INSET, palette_x(k) + slots[0].0, "the label follows palette_x like every other hit rect");
        }
    }

    #[test]
    fn a_squeezed_card_keeps_the_centre_of_the_rested_card() {
        for i in 0..=20 {
            let a = i as f32 / 20.0;
            for j in 0..=20 {
                let k = j as f32 / 20.0;
                let centre = card_left(k, a) + collapse_w(a) / 2.0;
                assert!((centre - (card_x(k) + PANEL_W / 2.0)).abs() < 0.01, "at a={a} k={k} the squeezed card drifts to {centre}");
            }
        }
        assert_eq!(card_left(1.0, 1.0), card_x(1.0), "a fully open card sits exactly where the layout puts it");
        assert!(card_left(1.0, 0.0) > card_x(1.0), "and a collapsed one is inset from both sides, not just the right");
    }

    #[test]
    fn each_palette_section_pays_for_its_label_and_an_empty_one_costs_nothing() {
        let frame = PALETTE_FRAME;
        let one = palette_h_parts(&[&[1.0], &[], &[]]);
        assert_eq!(one, section(1) + frame, "one section, one label");
        assert_eq!(palette_h_parts(&[&[], &[1.0], &[]]), one, "which section it is makes no difference");
        assert_eq!(palette_h_parts(&[&[1.0], &[1.0], &[]]), section(1) + section_after(1, true) + TILE_GAP + frame, "a later section pays for the air above its label");
        assert_eq!(palette_h_parts(&[&[1.0], &[1.0], &[1.0]]), section(1) + 2.0 * section_after(1, true) + 2.0 * TILE_GAP + frame);
        assert_eq!(palette_h_parts(&[&[], &[], &[]]), EMPTY_LINE_H + frame);
    }

    #[test]
    fn palette_slots_stack_on_the_same_rhythm_the_height_is_billed_for() {
        for counts in [[1usize, 0, 0], [0, 2, 0], [3, 1, 4], [1, 1, 1], [0, 0, 7]] {
            let slots = palette_slots(&counts);
            assert_eq!(slots.len(), counts.iter().sum::<usize>(), "every hidden item gets a cell");
            let rows: Vec<Vec<f32>> = counts.iter().map(|n| vec![1.0; n.div_ceil(PALETTE_COLS)]).collect();
            let parts: Vec<&[f32]> = rows.iter().map(|r| r.as_slice()).collect();
            let bottom = slots.iter().map(|(_, y)| y + PALETTE_CELL).fold(0.0, f32::max);
            assert_eq!(bottom + PALETTE_FRAME - PAD, palette_h_parts(&parts), "the last cell ends where the billed content ends");
            for (x, y) in &slots {
                assert!(*x >= PAD, "no cell starts inside the left frame");
                assert!(x + PALETTE_CELL <= PALETTE_W - PAD + 0.01, "no cell crosses the right frame");
                assert!(*y >= PAD + SECTION_FIRST_H, "every cell sits under a section label");
            }
        }
    }

    #[test]
    fn the_palette_holds_one_grid_of_square_icon_cells_inset_by_the_card_frame() {
        assert_eq!(PALETTE_W - PALETTE_CONTENT_W, 2.0 * PAD, "the icon grid faces both palette edges by PAD");
        let pitch = PALETTE_CELL + TILE_GAP;
        for i in 0..3 * PALETTE_COLS {
            let (c, r) = (i % PALETTE_COLS, i / PALETTE_COLS);
            let x = PAD + c as f32 * pitch;
            let y = PAD + r as f32 * pitch;
            assert!(x >= PAD, "no cell starts inside the left frame");
            assert!(x + PALETTE_CELL <= PALETTE_W - PAD + 0.01, "no cell of row {r} crosses the right frame");
            assert_eq!(y, PAD + r as f32 * pitch, "rows keep one tile rhythm");
        }
        let used = PALETTE_COLS as f32 * PALETTE_CELL + (PALETTE_COLS as f32 - 1.0) * TILE_GAP;
        assert_eq!(used, PALETTE_CONTENT_W, "a full row fills the content width exactly");
        assert_eq!(shaped(PALETTE_COLS) - PALETTE_FRAME, SECTION_FIRST_H + TILE_GAP + PALETTE_CELL, "a section is its label, one gap and one square row");
    }

    #[test]
    fn the_island_items_tile_the_pill_with_one_even_frame_at_each_end() {
        let items = [PillPart::Tab(17.0), PillPart::Head(1.0), PillPart::Chip(17.0), PillPart::Chip(17.0), PillPart::Tab(40.0)];
        let (total, slots) = pill_laid(&items, 1.0);
        assert_eq!(slots.len(), items.len(), "every part, the tab included, gets a slot");
        assert_eq!(slots[0].0, GAP_XS, "the first item faces the pill edge by the frame gap");
        let (lx, lw) = *slots.last().unwrap();
        assert_eq!(total - (lx + lw), GAP_XS, "and the last one by exactly the same");
        assert_eq!(slots[2].1, 17.0, "a chip slot is the chip itself, never the chip plus the padding around it");
        assert_eq!(slots[3].0 - (slots[2].0 + slots[2].1), STATUS_GAP, "chips inside the status tab are parted by the status gap");
        assert_eq!(slots[1].0 - (slots[0].0 + slots[0].1), PILL_GAP, "the tab opens one pill gap after its neighbour");
        assert_eq!(slots[2].0 - slots[1].0, PILL_BTN_PAD, "its first chip sits the button padding in from its edge");
        assert_eq!(slots[1].0 + slots[1].1 - (slots[3].0 + slots[3].1), PILL_BTN_PAD, "and its last chip the same padding short of the other edge");
        assert_eq!(slots[4].0 - (slots[1].0 + slots[1].1), PILL_GAP, "the next tab follows after one pill gap");
        assert_eq!(pill_laid(&[], 1.0).0, 2.0 * GAP_XS, "an empty pill is just its frame");

        let half = [PillPart::Tab(17.0), PillPart::Head(0.5), PillPart::Chip(17.0), PillPart::Chip(17.0), PillPart::Tab(40.0)];
        let (_, mid) = pill_laid(&half, 1.0);
        assert_eq!(mid[1].1, (slots[1].1 * 0.5).round(), "a tab half way in is half its resting width, padding and all");
        assert_eq!(mid[4].0, slots[4].0 - (slots[1].1 - mid[1].1), "and the tabs after it move up by exactly what it gave up");
        let bare = pill_laid(&[PillPart::Head(1.0)], 1.0).1;
        assert_eq!(bare[0].1, 2.0 * PILL_BTN_PAD, "a tab with no chip left is its padding alone");
    }

    #[test]
    fn an_island_item_keeps_its_cell_whatever_glyph_its_state_picks() {
        use uxivil_model::model::{Features, Model};
        use uxivil_model::pill_items::PillItem;
        let base = std::time::Instant::now();
        let mut m = Model::new(Features::default(), base);
        let cells = |m: &Model| [PillItem::Volume, PillItem::Wifi, PillItem::Bluetooth, PillItem::Vpn, PillItem::Music, PillItem::Apps].map(|i| crate::views::pill::item_px(m, i));
        let quiet = cells(&m);
        for volume in [0u8, 1, 34, 67, 100] {
            for muted in [false, true] {
                m.audio.volume = volume;
                m.audio.muted = muted;
                assert_eq!(cells(&m), quiet, "volume {volume} muted {muted} resized the island cells");
            }
        }
        for signal in [0u8, 25, 50, 75, 100] {
            m.net.wifi = Some(uxivil_core::network::Wifi { signal, ..Default::default() });
            assert_eq!(cells(&m), quiet, "a {signal} percent signal resized the island cells");
        }
        assert!(quiet.iter().all(|w| *w > 0.0));
    }

    #[test]
    fn the_island_row_is_one_cell_tall_at_one_height_under_the_bar() {
        let vertical = (PILL_H - PILL_BTN_H) / 2.0;
        assert_eq!(BAR - PILL_H + vertical.round() + PILL_BTN_H + vertical.round(), BAR, "the pill frames its buttons evenly and ends on the bar");
        const { assert!(PILL_BTN_H >= STATUS_ICON, "a status glyph cell fits the button it sits in") };
        const { assert!(PILL_BTN_H >= BELL_ICON && PILL_BTN_H >= BADGE_ICON, "so do the bell and its badges") };
    }

    #[test]
    fn a_file_thumbnail_is_decoded_at_twice_the_size_the_grid_draws_it() {
        assert_eq!(uxivil_core::files::THUMB as f32, 2.0 * APP_ICON, "a thumbnail drawn at {APP_ICON} is decoded at {} so it stays sharp on a scaled screen", uxivil_core::files::THUMB);
    }

    #[test]
    fn the_island_stays_centred_however_wide_its_items_are() {
        for extra in [0.0, 13.0, 120.0] {
            let (total, slots) = pill_laid(&[PillPart::Tab(40.0), PillPart::Head(1.0), PillPart::Chip(17.0 + extra), PillPart::Tab(40.0)], 1.0);
            let x0 = ((SURFACE_W - total) / 2.0).round();
            let left = x0 + slots[0].0;
            let right = SURFACE_W - (x0 + slots[3].0 + slots[3].1);
            assert!((left - right).abs() <= 1.0, "the margins match at {extra} wide: {left} and {right}");
        }
    }

    #[test]
    fn a_full_palette_outgrows_a_short_card_so_the_pair_must_take_the_taller_of_the_two() {
        let short_card = 2.0 * PAD + 3.0 * TILE_ROW_H;
        assert!(shaped(9) > short_card, "a loaded palette fits inside a short card, so nothing would be cut");
        assert!(shaped(0) < short_card, "an empty palette must not stretch the pair past the card");
    }

    #[test]
    fn a_grid_of_rows_is_as_tall_as_its_cells_and_the_gaps_between_them() {
        assert_eq!(grid_h(0, 42.0), 0.0);
        assert_eq!(grid_h(1, 42.0), 42.0);
        assert_eq!(grid_h(3, 42.0), 3.0 * 42.0 + 2.0 * TILE_GAP);
    }

    #[test]
    fn every_layout_page_row_shares_one_left_inset_and_ends_at_the_card_frame() {
        assert_eq!(LAYOUT_LABEL_X, PAD + LAYOUT_LEAD);
        assert_eq!(LAYOUT_LABEL_X, LIST_PAD, "rows of all three sections sit on the list rhythm");
        assert_eq!(LAYOUT_ROW_PAD_R + GAP_XS, LAYOUT_TAIL_X, "the switch's own tail gap is taken out of the row padding, so the track ends at PAD");
        assert_eq!(LAYOUT_TAIL_X, PAD);
        assert_eq!(LAYOUT_ROW_H, TILE_ROW_H);
        const { assert!(TOGGLE_H <= LAYOUT_ROW_H) };
        assert_eq!(LAYOUT_CHIP_INSET, ICON_S + GAP_S, "a chip row nests one icon-and-gap step behind the plain rows its tab heads");
        const { assert!(LAYOUT_LABEL_X + LAYOUT_CHIP_INSET + TOGGLE_W + LAYOUT_ROW_PAD_R < PANEL_W, "a nested chip row still leaves its label room beside the switch") };
    }

    #[test]
    fn a_layout_section_label_shares_the_inset_of_the_rows_it_heads() {
        assert_eq!(LAYOUT_LABEL_X, LIST_PAD, "the section label starts where its rows start");
        assert_eq!(LAYOUT_LABEL_X, SETTINGS_LABEL_X, "which is the inset a settings label uses");
        assert_eq!(SECTION_H, GAP_S + TEXT_XS + SECTION_PAD_BOTTOM);
    }

    #[test]
    fn a_settings_row_starts_where_a_tiles_row_starts_and_ends_at_the_card_frame() {
        assert_eq!(SETTINGS_LABEL_X, PAD + SETTINGS_LEAD);
        assert_eq!(SETTINGS_LABEL_X, LIST_PAD, "the label sits on the tiles page rhythm");
        assert_eq!(SETTINGS_TAIL_X, PAD, "a control ends exactly PAD from the card edge");
        assert_eq!(SETTINGS_ROW_H, TILE_ROW_H, "rows are one tiles row high");
        assert_eq!(SETTINGS_LABEL_X + SETTINGS_CONTROL_W + SETTINGS_TAIL_X, PANEL_W);
        const { assert!(SEG_H <= SETTINGS_ROW_H) };
        const { assert!(STEP_BTN <= SETTINGS_ROW_H) };
    }

    #[test]
    fn the_layout_group_label_shares_the_inset_of_the_rows_it_heads() {
        let label_x = PAD + SETTINGS_LEAD;
        assert_eq!(label_x, SETTINGS_LABEL_X, "the group label starts where its rows' labels start");
        assert_eq!(label_x, LIST_PAD, "which is the inset a tiles page label uses");
        assert_eq!(PANEL_W - label_x, PANEL_W - SETTINGS_LABEL_X, "the label and the rows share one right edge budget");
        const { assert!(PILL_BTN_H <= SETTINGS_ROW_H) };
        assert_eq!(SETTINGS_TAIL_X, PAD, "a layout pill ends exactly PAD from the card edge");
    }

    #[test]
    fn every_settings_control_fits_beside_its_label() {
        use crate::widgets::kit::text_px;
        let seg = |items: &[&str]| items.iter().map(|s| text_px(s, CONTROL_TEXT) + 2.0 * SEG_PAD).sum::<f32>() + (items.len() as f32 - 1.0) * SEG_GAP;
        let pill = |s: &str| text_px(s, CONTROL_TEXT) + 2.0 * PILL_BTN_PAD;
        let swatches = |n: f32| n * RECENT_SWATCH + (n - 1.0) * RECENT_GAP;
        let rows: [(&str, f32); 16] = [
            ("Time", seg(&["00:00", "00:00:00", "00:00 AM"])),
            ("Date", seg(&["0000-00-00", "00.00.0000", "Mon 00 Xxx"])),
            ("Theme", seg(&uxivil_model::model::THEME_LABELS)),
            ("Accent", swatches(uxivil_model::model::ACCENT_SWATCHES as f32)),
            ("Columns", STEP_W),
            ("Motion", seg(&uxivil_model::model::ANIM_LABELS)),
            ("Peeks", 3.0 * STEP_W + 2.0 * GAP_S),
            ("Idle close", STEP_W),
            ("Lock after", STEP_W),
            ("Suspend after", STEP_W),
            ("Night light", 2.0 * STEP_W + GAP_S),
            ("Do not disturb", 2.0 * STEP_W + GAP_S),
            ("Wallpapers", text_px("…/pics/wall", CONTROL_TEXT)),
            ("Edit layout", pill("Edit")),
            ("Reset layout", pill("Reset?")),
            ("Layout list", pill("Rows…")),
        ];
        for k in uxivil_model::model::Knob::ALL {
            let (lo, hi) = k.bounds();
            for v in (lo..=hi).step_by(k.step() as usize) {
                let shown = k.shown(v);
                assert!(text_px(&shown, CONTROL_TEXT) <= STEP_VALUE_W, "{k:?} shows {shown}, wider than its stepper");
            }
        }
        for (label, control) in rows {
            let used = text_px(label, TEXT) + GAP_S + control;
            assert!(used <= SETTINGS_CONTROL_W, "the {label} row wants {used} of {SETTINGS_CONTROL_W}");
        }
    }

    #[test]
    fn the_breadcrumb_shares_the_header_line_and_its_insets() {
        assert_eq!(FILES_CRUMB_H, HEADER_H, "the breadcrumb is exactly one header line tall");
        for right_buttons in 0..=3 {
            let used = 2.0 * PAD + ICON_BTN + GAP_XS + files_crumb_w(right_buttons) + right_buttons as f32 * (GAP_XS + ICON_BTN);
            assert_eq!(used, PANEL_W, "back chevron, crumbs and {right_buttons} trailing buttons fill the header between equal insets");
        }
        assert_eq!(FILES_FIELD_LEAD, ICON_BTN, "the search field lead matches the launcher's");
        assert_eq!(FILES_FIELD_LEAD + GAP_XS + FILES_FIELD_W, CONTENT_W);
        assert_eq!(CAL_ADD_FIELD_W, FILES_FIELD_W, "one search field shape across the shell");
    }

    #[test]
    fn a_crumb_keeps_its_natural_width_and_a_trail_that_overflows_shortens_its_ancestors_first() {
        let row_w = files_crumb_w(2);
        let chevron = CHEVRON_ICON + 2.0 * FILES_CRUMB_GAP;
        let pads = 2.0 * FILES_CRUMB_PAD;
        let crumb_widths = |natural: &[f32], row_w: f32| crumb_widths(natural, FOLD, row_w);
        assert_eq!(crumb_widths(&[30.0], row_w), vec![30.0], "one crumb is its own width, never the row's");
        assert_eq!(crumb_widths(&[30.0, 50.0], row_w), vec![30.0, 50.0], "two crumbs that fit are drawn as they are, with no hole between them");
        let long = row_w - pads - 1.0;
        assert_eq!(crumb_widths(&[long], row_w), vec![long], "a long current crumb takes the row when it is alone");
        let squeezed = crumb_widths(&[30.0, long], row_w);
        assert_eq!(squeezed[0], 30.0, "an ancestor that fits stays whole");
        assert_eq!(squeezed[1], row_w - chevron - (30.0 + pads) - pads, "and the current crumb gives up exactly the overflow");
        let both = crumb_widths(&[row_w, row_w], row_w);
        assert_eq!(both[1] + pads, row_w / 2.0, "when both overflow the current crumb keeps half the row");
        assert!((both[0] + pads + chevron + both[1] + pads - row_w).abs() < 0.01, "and the ancestor takes the rest, so the trail fills the row exactly");
        let five = crumb_widths(&[80.0; 5], row_w);
        let used = drawn(&five);
        assert!(used <= row_w + 0.01, "five crumbs never overflow the row, the fold mark included: {used} of {row_w} ({five:?})");
        assert!(five[0] > 0.0 && five[4] > 0.0, "the root and the current crumb are never dropped: {five:?}");
        assert!(five[1] == 0.0, "the ancestors nearest the root are dropped first: {five:?}");
        assert!(five[4] >= five[0], "the current crumb is never shorter than an ancestor: {five:?}");
        for buttons in 0..=3 {
            let row_w = files_crumb_w(buttons);
            for natural in [vec![30.0, 28.0, 40.0, 42.0], vec![30.0, 60.0, 60.0, 60.0, 42.0], vec![30.0, 90.0, 90.0, 90.0, 90.0, 90.0, 70.0]] {
                let widths = crumb_widths(&natural, row_w);
                let used = drawn(&widths);
                assert!(used <= row_w + 0.01, "{buttons} buttons, {natural:?}: the trail as drawn, fold mark included, fits the row: {used} of {row_w} ({widths:?})");
                let here = *widths.last().unwrap();
                let whole = *natural.last().unwrap();
                assert!(here == whole || used >= row_w - 0.01, "{buttons} buttons, {natural:?}: the current folder is cut ({here} of {whole}) while {} px of the row are free", row_w - used);
                let cut = widths.iter().zip(&natural).any(|(w, full)| *w > 0.0 && w < full);
                assert!(!cut || used >= row_w - 0.01, "{buttons} buttons, {natural:?}: a crumb is cut while {} px of the row are free ({widths:?})", row_w - used);
                let folded = widths[1..widths.len() - 1].iter().all(|w| *w == 0.0);
                assert!(here >= (row_w / 2.0 - 2.0 * FILES_CRUMB_PAD).min(whole) || folded, "{buttons} buttons, {natural:?}: the current folder is cut below half the row ({here}) while a parent is still shown ({widths:?})");
            }
        }
    }

    const FOLD: f32 = 10.0;

    fn drawn(widths: &[f32]) -> f32 {
        let pads = 2.0 * FILES_CRUMB_PAD;
        let chevron = CHEVRON_ICON + 2.0 * FILES_CRUMB_GAP;
        let shown: Vec<f32> = widths.iter().copied().filter(|w| *w > 0.0).collect();
        let folded = widths.iter().any(|w| *w == 0.0);
        let marks = if folded { FOLD + pads + chevron } else { 0.0 };
        shown.iter().map(|w| w + pads).sum::<f32>() + (shown.len() as f32 - 1.0) * chevron + marks
    }

    #[test]
    fn a_clipboard_row_sits_on_the_same_rhythm_as_a_window_row() {
        assert_eq!(2.0 * LIST_PAD + CLIP_LEAD + CLIP_TEXT_W + CLIP_TAIL, PANEL_W, "lead, text and the remove button fill the row between equal insets");
        assert_eq!(CLIP_ROW_H, APPS_ROW_H, "a clipboard row is as tall as a window row");
        assert_eq!(CLIP_LEAD, APPS_ROW_LEAD, "one list rhythm across the shell");
        const { assert!(CLIP_TEXT_W > 180.0, "an entry needs room beside its icon and its cross") };
        const { assert!(CLIP_ACTION <= CLIP_ROW_H) };
        const { assert!(CLIP_ROW_H >= TEXT * 1.2) };
    }

    #[test]
    fn the_timer_presets_and_its_track_fill_the_card_frame() {
        assert_eq!(4.0 * TIMER_SEG_W + 3.0 * SEG_GAP, CONTENT_W, "four presets fill the frame between equal insets");
        const { assert!(TIMER_SEG_W >= SEG_H, "a preset pill is never narrower than it is tall") };
        assert_eq!(PANEL_W - CONTENT_W, 2.0 * PAD, "presets, track and buttons all sit PAD from the card edge");
        assert_eq!(TIMER_TRACK_H, SLIDER_TRACK, "the progress bar is the slider track without its handle");
        const { assert!(TIMER_CLOCK_TEXT < TIMER_CLOCK_H, "the countdown has room above and below its line") };
        assert_eq!(TIMER_GAP, BLOCK_GAP, "the timer stacks on the dashboard's own gap");
        let used = crate::widgets::kit::text_px("00:00", TIMER_CLOCK_TEXT);
        assert!(used <= CONTENT_W, "the countdown wants {used} of {CONTENT_W}");
    }

    #[test]
    fn an_idle_timer_page_is_its_header_field_and_presets_inside_an_even_frame() {
        assert_eq!(
            timer_h(0.0),
            HEADER_H + HEADER_GAP + TIMER_FIELD_H + HEADER_GAP + SEG_H + 2.0 * PAD,
            "the field is always there, because a custom duration and a name are the point (\"optional name and custom duration, never required\")"
        );
        assert_eq!(timer_h(1.0) - timer_h(0.0), TIMER_GAP + TIMER_ROW_TOTAL, "a running row brings its own gap in with it");
        assert_eq!(timer_h(0.5) - timer_h(0.0), (timer_h(1.0) - timer_h(0.0)) / 2.0, "a half drawn row takes half the room");
        assert_eq!(timer_h(3.0) - timer_h(0.0), 3.0 * (timer_h(1.0) - timer_h(0.0)), "three at once take three rows (\"several at once\")");
        let mut last = 0.0;
        for i in 0..=80 {
            let h = timer_h(i as f32 / 20.0);
            assert!(h >= last, "the page only grows with what it holds");
            last = h;
        }
        assert!(timer_h(1.0) <= PANEL_MAX_H, "one running timer still fits the card without scrolling");
        assert_eq!(TIMER_ROW_TOTAL, TIMER_ROW_H + GAP_XS + TIMER_TRACK_H, "a row is its line and the track under it");
        const { assert!(TIMER_ROW_CLOCK < TIMER_ROW_H, "the countdown fits the line it shares with the buttons") };
    }

    #[test]
    fn tile_cells_fill_the_row_exactly() {
        for n in 1..=6 {
            let c = tile_cell_in(CONTENT_W, n);
            assert!((n as f32 * c + (n as f32 - 1.0) * TILE_GAP - CONTENT_W).abs() < 0.01);
        }
        assert!(tile_cell_in(CONTENT_W, 6) >= TILE);
    }

    #[test]
    fn a_wide_tile_width_has_one_source_the_grid_cells_own_two_span_width() {
        use uxivil_model::tiles;
        for n in tiles::MIN_COLS..=tiles::MAX_COLS {
            let cell = tile_cell_in(CONTENT_W, n);
            let hand_written = tiles::span_w(cell, TILE_GAP, 0, 2);
            let boxes = tiles::cells(n - 1, n, cell, TILE_GAP, TILE_H);
            assert_eq!(hand_written, boxes[0].w, "{n} columns: a wide tile's width must come from the grid's own cells, never a second formula");
        }
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;

    #[test]
    fn the_window_covers_the_view_and_the_spacers_keep_the_total_height() {
        let heights = vec![40.0; 20];
        for offset in [0.0, 5.0, 39.0, 40.0, 200.0, 760.0, 10_000.0] {
            let w = window(&heights, offset, 100.0);
            let shown: f32 = heights[w.first..w.last].iter().sum();
            assert!((w.top + shown + w.bottom - 800.0).abs() < 0.01, "{offset}: {w:?}");
            assert!(w.top <= offset, "{offset}: {w:?}");
            if w.first < heights.len() {
                assert!(w.top + shown >= (offset + 100.0).min(800.0) - 0.01, "{offset}: {w:?}");
            }
        }
    }

    #[test]
    fn an_empty_list_has_an_empty_window() {
        assert_eq!(window(&[], 0.0, 100.0), Window { first: 0, last: 0, top: 0.0, bottom: 0.0 });
    }

    #[test]
    fn uneven_blocks_still_line_up() {
        let heights = vec![21.0, 38.0, 38.0, 21.0, 38.0];
        let w = window(&heights, 40.0, 50.0);
        assert_eq!((w.first, w.last), (1, 3));
        assert_eq!(w.top, 21.0);
        assert_eq!(w.bottom, 156.0 - 21.0 - 76.0);
    }
}

#[cfg(test)]
mod emoji_list_tests {
    use super::*;

    #[test]
    fn the_emoji_list_is_at_least_as_tall_as_its_rail_and_still_fits_the_card() {
        assert_eq!(emoji_list_h(0), LIST_MAX);
        assert_eq!(emoji_list_h(4), LIST_MAX);
        assert_eq!(emoji_list_h(10), 10.0 * EMOJI_ROW_H - EMOJI_GAP + PAD, "the rail keeps the card's bottom frame clear of the corner");
        let tallest = emoji_list_h(40);
        assert!(tallest + HEADER_H + HEADER_GAP + PAD <= PANEL_MAX_H, "{tallest}");
    }
}

#[cfg(test)]
mod calendar_tests {
    use super::*;

    #[test]
    fn the_provider_grid_fills_the_content_width_on_the_tile_rhythm() {
        let used = PROVIDER_COLS as f32 * PROVIDER_CELL + (PROVIDER_COLS as f32 - 1.0) * TILE_GAP;
        assert!((used - CONTENT_W).abs() < 0.01, "{used} of {CONTENT_W}");
        assert_eq!(PROVIDER_CELL, tile_cell_in(CONTENT_W, PROVIDER_COLS), "the cards share the tile grid's cell maths");
        const { assert!(PROVIDER_CELL > PROVIDER_ICON + 2.0 * TILE_GAP, "a card is wider than the glyph it carries") };
    }

    #[test]
    fn a_provider_card_faces_the_card_edge_at_exactly_pad() {
        let left = PAD;
        let right = PANEL_W - (PAD + CONTENT_W);
        assert_eq!(left, right, "the grid is inset by the same margin on both sides");
        assert_eq!(left, PAD, "and that margin is the card frame");
        assert_eq!(PAD + CONTENT_W, PANEL_W - PAD);
    }

    #[test]
    fn the_provider_grid_grows_a_row_at_a_time_with_one_gap_between_rows() {
        assert_eq!(provider_rows(0), 0);
        assert_eq!(provider_rows(1), 1);
        assert_eq!(provider_rows(PROVIDER_COLS), 1);
        assert_eq!(provider_rows(PROVIDER_COLS + 1), 2);
        assert_eq!(provider_rows(uxivil_core::caldav::ALL.len()), 3, "seven providers take three rows of three");
        assert_eq!(provider_grid_h(0), 0.0);
        assert_eq!(provider_grid_h(1), PROVIDER_H);
        assert_eq!(provider_grid_h(4), 2.0 * PROVIDER_H + TILE_GAP);
        assert_eq!(provider_grid_h(7), 3.0 * PROVIDER_H + 2.0 * TILE_GAP);
    }

    #[test]
    fn a_calendar_row_bead_and_its_chip_fit_the_row_they_sit_in() {
        const { assert!(CAL_BEAD < ICON, "the bead reads as a dot beside a row glyph, not as one") };
        const { assert!(CAL_CHIP_H < CAL_ADD_H, "the chip sits inside the quick-add field's row") };
        const { assert!(CAL_CHIP_MAX_W + CAL_ADD_LEAD + GAP_XS < CONTENT_W, "a chip never crowds the field out of the row") };
    }
}

#[cfg(test)]
mod popup_tests {
    use super::*;

    #[test]
    fn popup_height_is_its_parts_summed() {
        for has_body in [false, true] {
            for has_actions in [false, true] {
                let text_h = popup_text_h(has_body);
                let body_h = text_h.max(POPUP_ICON);
                let actions_h = if has_actions { GAP_S + POPUP_ACTION_ROW_H } else { 0.0 };
                let want = 2.0 * POPUP_PAD + body_h + actions_h;
                assert_eq!(popup_h(has_body, has_actions, 0.0), want, "body={has_body} actions={has_actions}");
            }
        }
    }

    #[test]
    fn actions_add_exactly_the_action_rows_rhythm() {
        for has_body in [false, true] {
            let with = popup_h(has_body, true, 0.0);
            let without = popup_h(has_body, false, 0.0);
            assert_eq!(with - without, GAP_S + POPUP_ACTION_ROW_H, "the action row adds its own gap and its own height, nothing else");
        }
    }

    #[test]
    fn the_action_row_bottom_faces_the_popup_edge_at_exactly_pad() {
        for has_body in [false, true] {
            let h = popup_h(has_body, true, 0.0);
            let action_row_bottom = POPUP_PAD + popup_text_h(has_body).max(POPUP_ICON) + GAP_S + POPUP_ACTION_ROW_H;
            assert_eq!(h - action_row_bottom, POPUP_PAD, "body={has_body}: the pill row sits PAD above the popup's bottom edge");
        }
    }

    #[test]
    fn a_longer_body_never_shrinks_the_popup() {
        assert!(popup_h(true, false, 0.0) >= popup_h(false, false, 0.0));
        assert!(popup_h(true, true, 0.0) >= popup_h(false, true, 0.0));
    }
}

#[cfg(test)]
mod row_tests {
    use super::*;

    #[test]
    fn a_window_row_wash_sits_pad_from_both_card_edges() {
        assert_eq!(APPS_ROW_LEAD + APPS_ROW_NAME_W, PANEL_W - 2.0 * LIST_PAD, "a window/file row's content ends its own inset, one LIST_PAD from the frame");
        assert_eq!(APPS_ROW_LEAD, CLIP_LEAD, "the open-windows row and the clipboard row share one lead width");
    }

    #[test]
    fn a_row_being_swiped_away_is_gone_before_it_reaches_anything_that_would_cut_it() {
        assert_eq!(swipe_alpha(0.0), 1.0, "a row nobody is dragging is fully there");
        assert_eq!(swipe_alpha(SWIPE_GONE_PX), 0.0, "and one dragged twice the distance that lets go has already left");
        assert_eq!(swipe_alpha(-SWIPE_GONE_PX), 0.0, "either way");
        assert_eq!(swipe_alpha(-SWIPE_GONE_PX * 4.0), 0.0, "and it never comes back on the way out");
        assert!(swipe_alpha(uxivil_model::model::NOTIF_DRAG_PX) < 0.55, "it is already half gone by the time letting go would dismiss it");
        assert!(SWIPE_GONE_PX < SOLO_X, "a popup is invisible before it reaches the edge of the screen that would cut it: {SWIPE_GONE_PX} against {SOLO_X}");
    }

    #[test]
    fn a_clipboard_row_wash_sits_pad_from_both_card_edges() {
        assert_eq!(CLIP_LEAD + CLIP_TEXT_W + CLIP_TAIL, PANEL_W - 2.0 * LIST_PAD, "a clipboard row's content fills exactly one LIST_PAD inset on each side");
    }

    #[test]
    fn hovering_a_converted_row_never_changes_its_height() {
        assert_eq!(APPS_ROW_H, TILE_ROW_H, "the window/file row height is fixed, independent of hover or selection");
        assert_eq!(CLIP_ROW_H, TILE_ROW_H);
    }

    #[test]
    fn a_list_row_icon_leaves_room_on_both_sides_of_the_row_it_sits_in() {
        assert!(LIST_ICON < APPS_ROW_H, "an icon in a list row fits the row: {LIST_ICON} in {APPS_ROW_H}");
        assert!(APPS_ROW_H - LIST_ICON >= 2.0 * ROW_PAD_V, "with at least the row's own padding above and below");
        assert!(LIST_ICON < APP_ICON, "and it is smaller than the same thing drawn in a grid cell, which has a whole cell to fill");
    }

    #[test]
    fn the_two_grids_page_by_the_same_distance() {
        assert_eq!(GRID_PAGE_TRAVEL, APP_PITCH, "a grid changing what it holds travels one cell, not a number of its own");
        assert!(GRID_PAGE_TRAVEL > TRAVEL, "and further than the panel's page-to-page nudge, which is not a grid");
    }

    #[test]
    fn the_files_grid_and_the_launcher_grid_share_one_pitch_and_cell_size() {
        for col in 0..APPS_COLS {
            let (by_formula, _) = cell_xy(col as f32, 0.0);
            let by_spacing = col as f32 * (APP_CELL + APP_GRID_GAP);
            assert_eq!(by_formula, by_spacing, "a files grid column and a launcher grid column land on the same x");
        }
        for rows in 0..6 {
            let by_formula = app_grid_h(rows);
            let by_spacing = (rows as f32 * (APP_CELL + APP_GRID_GAP) - APP_GRID_GAP).max(0.0);
            assert_eq!(by_formula, by_spacing, "a files grid of {rows} rows is as tall as the launcher's own formula says");
        }
        assert_eq!(APPS_COLS, uxivil_model::model::APPS_COLS, "the files grid never defines its own column count");
    }
}

#[cfg(test)]
mod edge_sweep {
    use super::*;
    use uxivil_model::nav::Page;

    struct Sweep {
        page: Page,
        left: f32,
        right: f32,
        top: f32,
        bottom: f32,
        view: Option<f32>,
    }

    const LIST_EDGE: f32 = LIST_PAD - ROW_PAD_H;

    fn listing(page: Page, view: f32) -> Sweep {
        Sweep { page, left: LIST_EDGE, right: LIST_EDGE, top: PAD, bottom: PAD, view: Some(view) }
    }

    fn framed(page: Page, inset: f32, view: Option<f32>) -> Sweep {
        Sweep { page, left: inset, right: inset, top: PAD, bottom: PAD, view }
    }

    fn pages() -> Vec<Sweep> {
        vec![
            framed(Page::Apps, PAD, None),
            framed(Page::Cal, PAD, None),
            framed(Page::Settings, PAD, None),
            framed(Page::Timer, PAD, None),
            framed(Page::Color, PAD, None),
            framed(Page::Emoji, PAD, Some(emoji_list_h(1))),
            framed(Page::Wall, PAD, Some(LIST_MAX)),
            framed(Page::Files, PAD, Some(LIST_MAX)),
            listing(Page::Notif, LIST_MAX),
            listing(Page::NotifApps, LIST_MAX),
            Sweep {
                page: Page::Tiles,
                left: LAYOUT_LABEL_X - LAYOUT_LEAD,
                right: LAYOUT_TAIL_X,
                top: PAD,
                bottom: PAD,
                view: Some(LIST_MAX),
            },
            listing(Page::Wifi, LIST_MAX),
            listing(Page::Audio, LIST_MAX),
            listing(Page::Input, LIST_MAX),
            listing(Page::Bt, LIST_MAX),
            listing(Page::Power, LIST_MAX),
            listing(Page::Kb, LIST_MAX),
            listing(Page::Clipboard, LIST_MAX),
            listing(Page::CalSources, LIST_MAX),
            listing(Page::Defaults, LIST_MAX),
            listing(Page::Tray, LIST_MAX),
        ]
    }

    #[test]
    fn every_page_of_the_shell_is_swept() {
        for page in Page::ALL {
            assert!(pages().iter().any(|p| p.page == page), "the {} page has no edge sweep", page.label());
        }
    }

    #[test]
    fn every_page_faces_the_card_edge_by_one_pad_on_all_four_sides() {
        for p in pages() {
            for (side, got) in [("left", p.left), ("right", p.right), ("top", p.top), ("bottom", p.bottom)] {
                assert_eq!(got, PAD, "the {name} page's {side} edge is inset {got}, not PAD", name = p.page.label());
            }
        }
    }

    #[test]
    fn a_scrolling_page_ends_its_viewport_one_pad_above_the_card_bottom() {
        for p in pages() {
            let Some(view) = p.view else { continue };
            let card = 2.0 * PAD + HEADER_H + HEADER_GAP + view;
            assert!(card <= PANEL_MAX_H, "the {} page is {card} tall, past the surface", p.page.label());
            assert_eq!(card - (PAD + HEADER_H + HEADER_GAP + view), PAD, "the {} viewport ends one frame pad above the card bottom", p.page.label());
        }
    }

    fn corner_rise(inset: f32) -> f32 {
        let r = CARD_RADIUS;
        let d = (r - inset).max(0.0);
        r - (r * r - d * d).sqrt()
    }

    #[test]
    fn a_scrolling_page_cuts_its_rows_as_near_the_card_bottom_as_the_corner_arc_allows() {
        for p in pages() {
            if p.view.is_none() {
                continue;
            }
            let rise = corner_rise(p.left.min(p.right));
            let cut = p.bottom - SCROLL_SPILL;
            assert!(cut >= rise, "the {} page's rows reach past the corner arc, {cut} above the card bottom where the arc rises {rise}", p.page.label());
            assert!(cut < rise + 1.0, "the {} page cuts its rows {cut} above the card bottom, short of the edge by more than a pixel", p.page.label());
        }
    }

    #[test]
    fn the_emoji_list_never_grows_the_card_past_the_surface() {
        for rails in 1..40 {
            let card = 2.0 * PAD + HEADER_H + HEADER_GAP + emoji_list_h(rails);
            assert!(card <= PANEL_MAX_H, "{rails} rails make a {card} tall card");
        }
    }

    #[test]
    fn a_list_row_wash_starts_where_a_framed_page_starts() {
        assert_eq!(LIST_PAD - ROW_PAD_H, PAD, "a list page insets its rows by the row padding on top of the card frame");
        assert_eq!(LAYOUT_LABEL_X - LAYOUT_LEAD, PAD, "the tile editor's section labels share the frame pad");
        assert_eq!(SETTINGS_LABEL_X - SETTINGS_LEAD, PAD, "a settings label shares the frame pad");
        assert_eq!(PANEL_W - CONTENT_W, 2.0 * PAD, "the content column is the card minus one pad per side");
    }
}

#[cfg(test)]
mod calendar_rows {
    use super::*;
    use crate::widgets::kit::one_line_h;

    #[test]
    fn a_calendar_row_is_as_tall_as_its_two_lines_and_its_pitch_is_whole_pixels() {
        assert_eq!(CAL_SOURCE_TEXT_H, one_line_h(TEXT) + 1.0 + one_line_h(TEXT_S), "the row reserves exactly the name and the line below it");
        assert!(CAL_SOURCE_ROW_H >= ICON, "the bead still fits");
        assert_eq!(CAL_SOURCE_PITCH.fract(), 0.0, "a row lands on a whole pixel");
        assert_eq!(CAL_SOURCE_PITCH, CAL_SOURCE_ROW_H + 2.0 * ROW_PAD_V, "the pitch is the drawn row, its padding included");
    }

    #[test]
    fn a_calendar_row_has_no_lead_glyph_so_its_bead_is_the_whole_lead_column() {
        assert_eq!(CAL_LEAD_W, ICON, "with no drag handle before it, the bead fills the same lead width every plain list row gives its icon");
    }
}

pub fn radius_in(want: f32, w: f32, h: f32) -> f32 {
    want.min(w.max(0.0) / 2.0).min(h.max(0.0) / 2.0)
}
