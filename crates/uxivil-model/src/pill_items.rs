const BOARD: &str = "board";
const LEGACY_FIRST_BOARD: &str = "status";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PillItem {
    Apps,
    Workspaces,
    Clock,
    Cal,
    Dash(u8),
    Layout,
    Music,
    Volume,
    Bluetooth,
    Vpn,
    Wifi,
    Battery,
    Tray,
    Bell,
}

impl PillItem {
    pub const ALL: [PillItem; 14] = [
        PillItem::Apps,
        PillItem::Workspaces,
        PillItem::Clock,
        PillItem::Cal,
        PillItem::Dash(0),
        PillItem::Layout,
        PillItem::Music,
        PillItem::Volume,
        PillItem::Bluetooth,
        PillItem::Vpn,
        PillItem::Wifi,
        PillItem::Battery,
        PillItem::Tray,
        PillItem::Bell,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PillItem::Apps => "apps",
            PillItem::Workspaces => "workspaces",
            PillItem::Clock => "clock",
            PillItem::Cal => "calendar",
            PillItem::Dash(n) => crate::scripts::intern(&format!("{BOARD}{}", n + 1)),
            PillItem::Layout => "layout",
            PillItem::Music => "music",
            PillItem::Volume => "volume",
            PillItem::Bluetooth => "bluetooth",
            PillItem::Vpn => "vpn",
            PillItem::Wifi => "wifi",
            PillItem::Battery => "battery",
            PillItem::Bell => "bell",
            PillItem::Tray => "tray",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PillItem::Apps => "Apps",
            PillItem::Workspaces => "Workspaces",
            PillItem::Clock => "Clock",
            PillItem::Cal => "Calendar",
            PillItem::Dash(n) => crate::scripts::intern(&format!("Dashboard {}", n + 1)),
            PillItem::Layout => "Layout",
            PillItem::Music => "Music",
            PillItem::Volume => "Volume",
            PillItem::Bluetooth => "Bluetooth",
            PillItem::Vpn => "VPN",
            PillItem::Wifi => "Network",
            PillItem::Battery => "Battery",
            PillItem::Bell => "Notifications",
            PillItem::Tray => "Tray",
        }
    }

    pub fn parse(s: &str) -> Option<PillItem> {
        if s == LEGACY_FIRST_BOARD {
            return Some(PillItem::Dash(0));
        }
        if let Some(n) = s.strip_prefix(BOARD).and_then(|d| d.parse::<u8>().ok()).filter(|n| *n >= 1) {
            return Some(PillItem::Dash(n - 1));
        }
        PillItem::ALL.into_iter().find(|i| i.name() == s)
    }

    pub fn dash(self) -> Option<u8> {
        match self {
            PillItem::Dash(n) => Some(n),
            _ => None,
        }
    }

    pub fn chip(self) -> bool {
        matches!(self, PillItem::Layout | PillItem::Music | PillItem::Volume | PillItem::Bluetooth | PillItem::Vpn | PillItem::Wifi)
    }

    pub fn chips() -> impl Iterator<Item = PillItem> {
        PillItem::ALL.into_iter().filter(|i| i.chip())
    }

    pub fn quick_action(self) -> Option<crate::tiles::Tile> {
        use crate::tiles::Tile;
        match self {
            PillItem::Layout => Some(Tile::Kb),
            PillItem::Bluetooth => Some(Tile::Bt),
            PillItem::Vpn => Some(Tile::Vpn),
            PillItem::Wifi => Some(Tile::Wifi),
            _ => None,
        }
    }

    pub fn widget(self) -> Option<crate::blocks::Block> {
        use crate::blocks::Block;
        match self {
            PillItem::Volume => Some(Block::Volume),
            PillItem::Music => Some(Block::Media),
            _ => None,
        }
    }

    pub fn opens(self) -> Option<crate::nav::View> {
        use crate::nav::{Page, View};
        match self {
            PillItem::Apps => Some(View::Page(Page::Apps)),
            PillItem::Cal => Some(View::Page(Page::Cal)),
            PillItem::Dash(n) => Some(View::Dash(n)),
            PillItem::Bell => Some(View::Page(Page::Notif)),
            _ => None,
        }
    }
}

impl crate::ordered::Named for PillItem {
    const ALL: &'static [PillItem] = &PillItem::ALL;

    fn name(self) -> &'static str {
        PillItem::name(self)
    }

    fn parse(s: &str) -> Option<PillItem> {
        PillItem::parse(s)
    }

    fn keeps_one(self) -> bool {
        self.dash().is_some()
    }
}

pub type PillItems = crate::ordered::Ordered<PillItem>;

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_missing_file_is_todays_order_with_everything_on() {
        let p = PillItems::default();
        assert_eq!(p.shown(), PillItem::ALL.to_vec());
        assert!(p.hidden().is_empty());
        assert_eq!(PillItems::from_names(&[]), p);
    }

    #[test]
    fn names_round_trip_with_order_and_hidden_marks() {
        let mut p = PillItems::default();
        assert!(p.set_on(PillItem::Wifi, false));
        assert!(p.move_to(PillItem::Bell, 0));
        let names = p.names();
        assert_eq!(names[0], "bell", "any tab can lead the file");
        assert_eq!(names[1], "apps");
        assert!(names.contains(&"-wifi".to_string()));
        assert_eq!(PillItems::from_names(&names), p);
    }

    #[test]
    fn a_saved_list_keeps_its_order_and_ignores_junk_while_new_items_arrive_on() {
        let p = PillItems::from_names(&s(&["battery", "junk", "-wifi"]));
        assert_eq!(p.shown().first(), Some(&PillItem::Battery), "the file's order holds: an icon no longer pulls a dashboard tab to its place, since any dashboard tab can wear it (\"there should be 0 technical difference\", 2026-10-04)");
        assert_eq!(p.all().count(), PillItem::ALL.len());
        assert!(!p.is_on(PillItem::Wifi));
        assert!(p.is_on(PillItem::Volume), "an item the file never mentions stays on");
        assert!(p.is_on(PillItem::Dash(0)), "a file from before the tab existed shows it");
    }

    #[test]
    fn an_island_file_naming_tabs_the_shell_does_not_have_loads_the_rest_as_saved_and_saves_back_clean() {
        let saved = s(&["apps", "workspaces", "status", "bluetooth", "vpn", "layout", "music", "volume", "wifi", "battery", "-dashboard3", "clock", "-dashboard4", "-dashboard2", "calendar", "bell", "tray"]);
        let p = PillItems::from_names(&saved);
        let known: Vec<String> = saved.iter().filter(|n| !n.contains("dashboard")).map(|n| if n == "status" { "board1".to_string() } else { n.clone() }).collect();
        assert_eq!(p.names(), known, "the lines about tabs the shell does not have are dropped, every other tab keeps its place and its switch, and the first dashboard, saved as \"status\" before there were more, saves back under the name every dashboard has");
        assert_eq!(p.all().count(), PillItem::ALL.len(), "nothing the shell does have goes missing");
        assert!(p.hidden().is_empty(), "and nothing is switched off by a line that was never about it");
        assert_eq!(p.index(PillItem::Dash(0)), Some(2), "the dashboard tab keeps the slot the file gave it");
        assert_eq!(PillItems::from_names(&p.names()), p, "what it saves back loads as itself");

        let whole = PillItems::default().names();
        for stranger in ["dashboard2", "-dashboard2", "dashboard", "-never-was"] {
            for at in 0..=whole.len() {
                let mut names = whole.clone();
                names.insert(at, stranger.to_string());
                assert_eq!(PillItems::from_names(&names), PillItems::default(), "{stranger:?} on line {at} is skipped, never read as a tab or as the end of the file");
            }
        }
    }

    #[test]
    fn only_the_way_back_to_the_dashboard_is_locked_on_and_every_other_tab_can_be_put_away() {
        let mut p = PillItems::default();
        for i in PillItem::ALL.into_iter().filter(|i| !i.chip() && *i != PillItem::Dash(0)) {
            assert!(p.set_on(i, false), "{i:?} opens nothing that cannot be reached another way, so it can be put away");
            assert!(p.set_on(i, true));
        }
        assert!(!p.set_on(PillItem::Dash(0), false), "the way back to the dashboard is the one tab that is locked on");
        assert!(!PillItems::from_names(&s(&["-clock"])).is_on(PillItem::Clock), "a file that puts the clock away is loaded as saved");
    }

    #[test]
    fn every_tab_including_apps_and_bell_can_take_any_end() {
        let mut p = PillItems::default();
        assert!(p.move_to_end(PillItem::Apps));
        assert_eq!(p.shown().last(), Some(&PillItem::Apps));
        assert!(p.move_to(PillItem::Bell, 0));
        assert_eq!(p.shown().first(), Some(&PillItem::Bell));
        let loaded = PillItems::from_names(&s(&["bell", "clock", "board1", "wifi", "apps"]));
        assert_eq!(loaded.shown().first(), Some(&PillItem::Bell));
        assert!(loaded.index(PillItem::Apps) > loaded.index(PillItem::Dash(0)), "apps sits after the dashboard tab as saved");
    }

    #[test]
    fn a_hidden_bell_comes_back_where_it_was() {
        let mut p = PillItems::default();
        assert!(p.set_on(PillItem::Bell, false));
        assert_eq!(p.hidden(), vec![PillItem::Bell]);
        assert_eq!(p.shown().last(), Some(&PillItem::Tray), "its neighbour is last while it is away (the tray joined the kind on 2026-09-18: \"tray icons pls.\")");
        assert!(p.set_on(PillItem::Bell, true));
        assert_eq!(p.shown().last(), Some(&PillItem::Bell));
    }

    #[test]
    fn the_tab_that_opens_the_dashboard_can_never_be_hidden_while_its_chips_each_keep_their_own_switch() {
        let mut p = PillItems::default();
        assert!(p.set_on(PillItem::Vpn, false));
        assert!(!p.set_on(PillItem::Dash(0), false), "the way back to the dashboard is not a thing that can be put away");
        assert!(p.is_on(PillItem::Dash(0)));
        assert!(p.is_on(PillItem::Volume), "every other chip keeps its own switch");
        assert!(!p.is_on(PillItem::Vpn));
    }
}
