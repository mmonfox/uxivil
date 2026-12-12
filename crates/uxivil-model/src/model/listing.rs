use super::*;
use uxivil_core::tray::MenuEntry;

impl Model {
    pub fn list_len(&self, p: Page) -> Option<usize> {
        match p {
            Page::Clipboard => Some(self.board.entries.len()),
            Page::Notif => Some(self.notif.items.len()),
            Page::Tray => Some(self.tray_menu_rows().len()),
            Page::Wifi => Some(self.net.aps.len()),
            Page::Bt => Some(self.bt.devices.len()),
            _ => None,
        }
    }

    pub fn rows_only(&self, p: Page) -> bool {
        self.list_len(p).is_some()
    }

    pub fn tray_menu_rows(&self) -> Vec<&MenuEntry> {
        self.tray_menu_entries().iter().filter(|e| !e.separator).collect()
    }

    pub fn list_at(&self, p: Page) -> Option<usize> {
        match p {
            Page::Clipboard => self.board.entries.iter().position(|e| Some(crate::presence::id_of(e)) == self.board.hover),
            Page::Notif => self.notif.items.iter().position(|it| Some(it.id) == self.notices.hover),
            Page::Tray => self.tray_menu_rows().iter().position(|e| Some(e.id) == self.hover.menu),
            Page::Wifi => self.hover.ap,
            Page::Bt => self.bt.devices.iter().position(|d| Some(&d.path) == self.hover.device.as_ref()),
            _ => None,
        }
    }

    pub fn list_press_msg(&self, p: Page, i: usize) -> Option<Msg> {
        match p {
            Page::Clipboard => Some(Msg::ClipPick(self.board.entries.get(i)?.clone())),
            Page::Notif => {
                let it = self.notif.items.get(i)?;
                it.default_action.then(|| Msg::NotifAct(it.id, "default".to_string()))
            }
            Page::Tray => {
                let (id, _) = self.tray.menu.as_ref()?;
                let rows = self.tray_menu_rows();
                let e = rows.get(i)?;
                e.enabled.then(|| Msg::TrayMenuClick(id.clone(), e.id))
            }
            Page::Wifi => {
                let ap = self.net.aps.get(i)?;
                let busy = self.radios.wifi_busy.as_deref() == Some(ap.ssid.as_str());
                (!ap.active && !busy).then_some(Msg::PickAp(i))
            }
            Page::Bt => {
                let d = self.bt.devices.get(i)?;
                let busy = self.radios.bt_busy.as_deref() == Some(d.path.as_str());
                (!d.connected && !busy).then(|| Msg::BtConnect(d.path.clone()))
            }
            _ => None,
        }
    }

    pub(super) fn list_to(&mut self, p: Page, i: usize) {
        match p {
            Page::Clipboard => self.board.hover = self.board.entries.get(i).map(|e| crate::presence::id_of(e)),
            Page::Notif => self.notices.hover = self.notif.items.get(i).map(|it| it.id),
            Page::Tray => self.hover.menu = self.tray_menu_rows().get(i).map(|e| e.id),
            Page::Wifi => self.hover.ap = Some(i),
            Page::Bt => self.hover.device = self.bt.devices.get(i).map(|d| d.path.clone()),
            _ => {}
        }
    }

    pub(super) fn list_move(&mut self, d: i32, now: Instant) -> bool {
        let Some(p) = self.nav.page() else { return false };
        let Some(n) = self.list_len(p) else { return false };
        if n == 0 {
            return true;
        }
        let n = n as i32;
        self.island.touch(now);
        let next = match self.list_at(p) {
            Some(at) => (at as i32 + d).rem_euclid(n),
            None if d < 0 => n - 1,
            None => 0,
        };
        self.list_to(p, next as usize);
        self.paging.list.show(next as usize, n as usize);
        true
    }

    pub(super) fn list_press(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(p) = self.nav.page().filter(|p| self.rows_only(*p)) else { return };
        let Some(msg) = self.list_at(p).and_then(|i| self.list_press_msg(p, i)) else { return };
        self.handle(msg, now, fx);
    }
}
