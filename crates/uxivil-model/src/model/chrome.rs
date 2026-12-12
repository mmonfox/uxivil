use super::*;

use crate::pill_items::PillItem;

#[derive(Debug, Clone, Default)]
pub struct Hovers {
    pub color: Option<usize>,
    pub stop: Option<Item>,
    pub tiles: bool,
    pub slot: Option<usize>,
    pub(super) pointer_cell: Option<(usize, usize)>,
    pub(super) slot_page: usize,
    pub cal_row: Option<u64>,
    pub ap: Option<usize>,
    pub device: Option<String>,
    pub menu: Option<i32>,
}

const PAL_ADMIT_MS: u64 = 40;

impl Model {
    fn shows(&mut self, key: Key, on: bool, now: Instant) {
        self.presences.set(key, on, now);
    }

    fn pal_admit_gated(&self, now: Instant) -> bool {
        let scale = self.run.anim_scale;
        if scale <= 0.0 || self.palette_k() < 1.0 {
            return false;
        }
        match self.run.pal_admit_at {
            None => false,
            Some(last) => now.saturating_duration_since(last).as_millis() < dur(scale, PAL_ADMIT_MS) as u128,
        }
    }

    fn shows_in_turn(&mut self, key: Key, on: bool, now: Instant) {
        if on && !self.presences.shown(key) {
            if self.pal_admit_gated(now) {
                self.run.pal_pending = true;
                return;
            }
            self.run.pal_admit_at = Some(now);
        }
        self.shows(key, on, now);
    }

    fn drawn(&self, item: Item) -> bool {
        match self.drag.live {
            true => self.item_supported(item),
            false => self.item_available(item),
        }
    }

    pub(super) fn tiles_resting_on_the_grid(&self) -> Vec<(Tile, bool)> {
        self.tiles.all().map(|(t, on)| (t, on && self.drawn(Item::Tile(t)))).collect()
    }

    pub(super) fn sync_presences(&mut self, now: Instant) {
        self.run.pal_pending = false;
        if let Some(pw) = &self.prompt.pw {
            self.prompt.pw_last = pw.clone();
        }
        let block_states: Vec<(u8, Block, bool)> = self
            .drag
            .boards
            .ids()
            .into_iter()
            .flat_map(|n| self.drag.boards.get(n).all().map(move |(b, on)| (n, b, on)))
            .map(|(n, b, on)| (n, b, on && self.drawn(Item::Block(b))))
            .collect();
        let tile_states = self.tiles_resting_on_the_grid();
        let pal_block_states: Vec<(Block, bool)> = self.blocks().all().map(|(b, on)| (b, !on && self.drawn(Item::Block(b)))).collect();
        let grid = self.blocks().is_on(Block::Tiles);
        let pal_tile_states: Vec<(Tile, bool)> = self.tiles.all().map(|(t, on)| (t, grid && !on && self.drawn(Item::Tile(t)))).collect();

        let mut pal_pill_spare = false;
        let worn = |n: u8, i: PillItem| self.drag.pills.is_on(PillItem::Dash(n)) && self.mirrored_on(n, i);
        let board = self.board();
        let pill_states: Vec<(PillItem, bool, bool)> = self
            .drag
            .pills
            .all()
            .map(|(i, on)| {
                let fits = self.drawn(Item::Pill(i)) && (!i.chip() || worn(board, i));
                (i, on && fits, !on && fits)
            })
            .collect();
        let chip_states: Vec<(u8, PillItem, bool)> = self
            .drag
            .boards
            .ids()
            .into_iter()
            .flat_map(|n| PillItem::chips().map(move |i| (n, i)))
            .map(|(n, i)| (n, i, self.drag.pills.is_on(i) && self.drawn(Item::Pill(i)) && worn(n, i)))
            .collect();
        for (i, on, spare) in pill_states {
            self.shows(pill_key(i), on, now);
            pal_pill_spare |= spare;
            self.shows_in_turn(Key::PalPill(i), spare, now);
        }
        for (n, i, on) in chip_states {
            self.shows(Key::Chip(n, i), on, now);
        }
        for n in self.drag.boards.ids() {
            let filled = block_states.iter().any(|(x, _, on)| *x == n && *on);
            self.shows(Key::DashEmpty(n), !filled, now);
        }
        for (n, b, on) in block_states {
            self.shows(block_key(n, b), on, now);
        }
        for (t, on) in tile_states {
            self.shows(tile_key(t), on, now);
        }
        for (b, spare) in &pal_block_states {
            self.shows_in_turn(Key::PalBlock(*b), *spare, now);
        }
        for (t, spare) in &pal_tile_states {
            self.shows_in_turn(Key::PalTile(*t), *spare, now);
        }
        let spare = pal_pill_spare || pal_block_states.iter().any(|(_, spare)| *spare) || pal_tile_states.iter().any(|(_, spare)| *spare);
        self.shows(Key::PalEmpty, !spare, now);
        self.shows(Key::TilesEdit, self.hover.tiles && self.nav.at_root(), now);

        let live_ws: Vec<u32> = self.ws.workspaces.iter().map(|w| w.id as u32).collect();
        let leaving_ws: Vec<u32> = self.spaces.leaving.keys().map(|id| *id as u32).collect();
        for id in live_ws.iter().chain(&leaving_ws) {
            self.presences.set(Key::Ws(*id), live_ws.contains(id), now);
        }
        self.shows(Key::WallEmpty, self.wall.list.is_empty(), now);

        self.shows(Key::CalAdd, self.cal.add.is_some(), now);
        self.shows(Key::CalAgenda, !self.agenda().is_empty(), now);
        self.shows(Key::CalAccount, self.cal.account.is_some(), now);
        self.shows(Key::CalProvider, self.cal.account.as_ref().is_some_and(|f| f.provider.is_some()), now);
        let rows_moving = self.cal_rows_moving();
        for r in self.calendar_rows() {
            let id = crate::presence::id_of(&r.name);
            let listed = r.account.is_some() && self.hover.cal_row == Some(id) && !rows_moving;
            self.shows(Key::CalShown(id), r.shown, now);
            self.shows(Key::CalRemove(id), listed, now);
            self.shows(Key::CalEdit(id), listed, now);
        }
        let agenda = self.agenda().len();
        for i in 0..agenda {
            self.shows(Key::CalRowDelete(i), self.cal.hover == Some(i), now);
        }

        self.shows(Key::Search, !self.launcher.query.is_empty(), now);
        self.shows(Key::FilesSearch, !self.files.query.is_empty(), now);
        let listing = self.nav.showing(Page::Files);
        let (nothing, picks) = match listing {
            false => (false, Vec::new()),
            true => {
                let rows = self.files_rows();
                let picked = self.files.selected.as_deref();
                let picks: Vec<(u64, bool)> = rows
                    .iter()
                    .filter(|e| !e.dir)
                    .map(|e| (crate::presence::id_of(&e.path.to_string_lossy()), picked == Some(e.path.as_path())))
                    .collect();
                (rows.is_empty(), picks)
            }
        };
        self.shows(Key::FilesEmpty, listing && nothing, now);
        let listed_files: Vec<u64> = picks.iter().map(|(file, _)| *file).collect();
        for (file, chosen) in picks {
            self.presences.set(Key::FilesChoices(file), chosen, now);
        }

        let clip_ids: Vec<u64> = self.board.entries.iter().map(|e| crate::presence::id_of(e)).collect();
        self.shows(Key::ClipEmpty, self.nav.showing(Page::Clipboard) && clip_ids.is_empty(), now);
        self.shows(Key::ClipClear, self.board.confirm.armed(), now);
        for id in &clip_ids {
            self.presences.set(Key::ClipEntry(*id), true, now);
            self.shows(Key::ClipRow(*id), self.board.hover == Some(*id), now);
        }
        self.shows(Key::LayoutReset, self.settings.confirm.armed(), now);

        let timer_ids: Vec<u32> = self.timer.list.iter().map(|r| r.id).collect();
        self.shows(Key::TimerBody, self.timer.armed(), now);
        self.shows(Key::TimerClear, timer_ids.len() > 1, now);
        self.shows(Key::TimerEmpty, !self.timer.armed() && self.nav.showing(Page::Timer), now);
        for id in &timer_ids {
            self.presences.set(Key::TimerRow(*id), true, now);
        }

        self.shows(Key::MediaTrack, self.media_seekable(), now);
        self.shows(Key::MediaTimes, self.playback.times, now);
        self.shows(Key::EmojiSearch, !self.emoji.query.is_empty(), now);
        self.shows(Key::AppsDots, self.app_pages() > 1, now);
        self.shows(Key::Scanning, self.bt.discovering, now);
        self.shows(Key::ClearAll, !self.notif.items.is_empty(), now);
        self.shows(Key::Password, self.prompt.pw.is_some(), now);
        self.shows(Key::PasswordError, self.prompt.pw.as_ref().is_some_and(|x| x.error.is_some()), now);
        let (field, info, error) = self.prompt.auth().map_or((false, false, false), |p| (p.asked > 0, p.info.is_some(), p.error.is_some()));
        self.shows(Key::AuthField, field, now);
        self.shows(Key::AuthInfo, info, now);
        self.shows(Key::AuthError, error, now);
        self.shows(Key::NotifEmpty, self.notif.items.is_empty(), now);
        let notified = self.notified_apps();
        self.shows(Key::NotifAppsEmpty, notified.is_empty(), now);
        for app in &notified {
            let id = crate::presence::id_of(app);
            self.shows(Key::AppMuted(id), self.app_muted(app), now);
        }
        self.shows(Key::WifiUnavailable, !self.net.available, now);
        self.shows(Key::WifiOff, self.net.available && !self.net.wifi_enabled, now);
        self.shows(Key::WifiEmpty, self.net.available && self.net.wifi_enabled && self.net.aps.is_empty(), now);
        self.shows(Key::BtEmpty, self.bt.powered && self.bt.devices.is_empty(), now);
        self.shows(Key::ColorEmpty, self.color.recents.is_empty(), now);

        let hits = self.launcher.hits.len();
        let app_files = self.launcher.files.len();
        let app_windows = self.launcher.windows.len();
        let empty = hits == 0 && self.launcher.answer.is_none() && self.launcher.quick.is_none() && app_files == 0 && app_windows == 0;
        self.shows(Key::AppsEmpty, empty, now);
        let grid_arriving = hits > 0 && !self.presences.shown(Key::AppsGrid);
        self.shows(Key::AppsGrid, hits > 0, now);
        self.shows(Key::AppsAnswer, self.launcher.answer.is_some(), now);
        self.shows(Key::AppsCommand, self.launcher.quick.is_some(), now);
        let windows_arriving = app_windows > 0 && !self.presences.shown(Key::AppsWindows);
        self.shows(Key::AppsWindows, app_windows > 0, now);
        let files_arriving = app_files > 0 && !self.presences.shown(Key::AppsFiles);
        self.shows(Key::AppsFiles, app_files > 0, now);

        self.shows(Key::BtRefresh, !self.bt.discovering, now);
        self.shows(Key::BtPaired, self.bt.devices.iter().any(|d| d.paired), now);
        self.shows(Key::BtNearby, self.bt.devices.iter().any(|d| !d.paired), now);
        self.shows(Key::AudioInput, !self.audio.sources.is_empty(), now);
        self.shows(Key::AudioInputEmpty, self.audio.sources.is_empty(), now);
        self.shows(Key::AudioApps, !self.audio.streams.is_empty(), now);
        self.shows(Key::ColorBody, !self.color.recents.is_empty(), now);
        self.shows(Key::ColorRecent, self.color.recents.len() > 1, now);
        for i in 0..3 {
            self.shows(Key::CopyHint(i), self.hover.color == Some(i), now);
        }

        let aps = self.net.aps.len();
        for i in 0..aps {
            let ap = &self.net.aps[i];
            let (secured, active) = (ap.secured, ap.active);
            self.shows(Key::ApLock(i), secured && !active, now);
            self.shows(Key::ApDisconnect(i), active, now);
        }
        let live_streams: Vec<u32> = self.audio.streams.iter().map(|s| s.id).collect();
        for id in &live_streams {
            self.presences.set(Key::Stream(*id), true, now);
        }
        let live_notifs: Vec<u32> = self.notif.items.iter().map(|n| n.id).collect();
        for id in &live_notifs {
            let (hovered, replying) = (self.notices.hover == Some(*id), self.notices.reply.as_ref().map(|(r, _)| *r) == Some(*id));
            self.presences.set(Key::Notif(*id), true, now);
            self.presences.set(Key::NotifDismiss(*id), hovered, now);
            self.presences.set(Key::NotifReply(*id), replying, now);
        }
        let tray_ids: Vec<u64> = self.tray_items().iter().map(|i| crate::presence::id_of(&i.id)).collect();
        for id in &tray_ids {
            self.presences.set(Key::TrayItem(*id), true, now);
        }

        let leaving_clips: Vec<u64> = self.board.leaving.keys().copied().collect();
        self.presences.retire(now, |k| match k {
            Key::ApLock(i) | Key::ApDisconnect(i) => i < aps,
            Key::Stream(id) => live_streams.contains(&id),
            Key::NotifDismiss(id) | Key::NotifReply(id) => live_notifs.contains(&id),
            Key::TrayItem(id) => tray_ids.contains(&id),
            Key::TimerRow(id) => timer_ids.contains(&id),
            Key::Ws(id) => live_ws.contains(&id) || leaving_ws.contains(&id),
            Key::CalRowDelete(i) => i < agenda,
            Key::ClipRow(id) => clip_ids.contains(&id),
            Key::ClipEntry(id) => clip_ids.contains(&id) || leaving_clips.contains(&id),
            Key::FilesChoices(id) => listed_files.contains(&id),
            _ => true,
        });
        let leaving_notices: Vec<u32> = self.notices.leaving.keys().copied().collect();
        for id in leaving_notices {
            self.presences.set(Key::Notif(id), false, now);
        }
        for id in leaving_clips {
            self.presences.set(Key::ClipEntry(id), false, now);
        }
        let alive = &self.presences;
        self.notices.leaving.sweep(|id| alive.shown(Key::Notif(*id)));
        self.board.leaving.sweep(|id| alive.shown(Key::ClipEntry(*id)));
        if !self.presences.shown(Key::AppsGrid) {
            self.launcher.hits_seen.clear();
        }
        self.sync_grid(grid_arriving, now);
        self.sync_windows(windows_arriving, now);
        self.sync_files(files_arriving, now);
    }
    pub(super) fn sync(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let h = self.region_h();
        if h != self.run.region_sent || now.duration_since(self.run.region_at) >= REGION_RESTATE {
            self.run.region_sent = h;
            self.run.region_at = now;
            fx.push(Effect::Region(h));
        }
        if let Some(m) = self.cal_month() {
            if self.cal.month != Some(m) {
                self.cal.month = Some(m);
                self.cal.events.clear();
                fx.push(Effect::Run(Action::LoadEvents(m.0, m.1)));
            }
        }
        if let Some(m) = self.cal_month().or_else(|| self.clock.today.map(|d| (d.year, d.month))) {
            if self.run.month_asked != Some(m) {
                self.run.month_asked = Some(m);
                fx.push(Effect::Run(Action::WantMonth(m.0, m.1)));
            }
        }
        let watching = self.nav.is_open() && self.profiles.available;
        if watching != self.run.profile_watching {
            self.run.profile_watching = watching;
            fx.push(Effect::Run(Action::ProfileWatch(watching)));
        }
        let load = self.nav.is_open() && self.shown_blocks().contains(&Block::System);
        if load != self.run.load_watching {
            self.run.load_watching = load;
            fx.push(Effect::Run(Action::LoadWatch(load)));
        }
        let k = self.keyboard();
        if k != self.run.keyboard_sent {
            self.run.keyboard_sent = k;
            fx.push(Effect::Keyboard(k));
        }
    }
}
