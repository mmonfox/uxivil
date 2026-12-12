use iced::widget::{column, container, stack};

use crate::widgets::Hover;
use iced::{Alignment, Element, Length};
use uxivil_core::notify::Notif;
use uxivil_model::nav::Page;
use uxivil_model::model::{Model, Msg, NOTIF_DRAG_PX};
use uxivil_model::presence::Key;

use crate::icons;
use crate::layout as l;
use crate::theme as t;
use crate::views::{aired, presence, Spaced};
use crate::widgets::kit::{action_row, screen, content_alpha, empty, ibtn_tip, ibtn_tip_sized, icon, line, list_row, reply_row, scroll, swipeable, switch, with_tip, Row};

pub fn page(m: &Model, a: f32) -> Element<'_, Msg> {
    let n = &m.notif;
    let right = vec![
        presence(m, Key::ClearAll, true, a, |k| ibtn_tip(icons::CLEAR_ALL, "Clear all", Msg::NotifClear, k, false)),
        ibtn_tip(icons::COG, "App notifications", Msg::Go(Page::NotifApps), a, false),
        with_tip(switch(m.radios.sw_dnd.k(), Msg::SetDnd(!n.paused), a), "Do not disturb", a),
    ];
    let mut list = Spaced::new(l::ROW_GAP);
    list = list.present(m, Key::NotifEmpty, a, |k| empty(icons::BELL, "Nothing new", k));
    for i in 0..=n.items.len() {
        for (_, (at, it)) in m.notices.leaving.iter() {
            if *at == i {
                list = notif_entry(m, list, it, a);
            }
        }
        if let Some(it) = n.items.get(i) {
            list = notif_entry(m, list, it, a);
        }
    }
    screen("Notifications", Page::Notif, right, a, scroll(list.into(), Page::Notif, m.paging.list.offset()))
}

fn notif_entry<'a>(m: &'a Model, list: Spaced<'a>, it: &'a Notif, a: f32) -> Spaced<'a> {
    let id = it.id;
    let dx = m.notif_dx(id);
    let air = list.air();
    let shown = presence(m, Key::Notif(id), false, a * l::swipe_alpha(dx), move |k| aired(air, notif_row(m, it, k)));
    list.push(m.presences.k(Key::Notif(id)), swipeable(shown, dx, move |x| Msg::NotifDragStart(id, x), Msg::NotifDragMove, Msg::NotifDragEnd))
}

fn notif_row<'a>(m: &'a Model, it: &'a Notif, a: f32) -> Element<'a, Msg> {
    let id = it.id;
    let sub = if it.body.is_empty() { it.app.clone() } else { format!("{} · {}", it.app, it.body.replace('\n', " ")) };
    let k = m.presences.k(Key::NotifDismiss(id));
    let age = container(line(it.age(), l::TEXT_S, t::dim(content_alpha(1.0 - k) * a)).line_height(1.0)).width(Length::Fill).height(Length::Fill).align_x(Alignment::End).align_y(Alignment::Center);
    let close = container(ibtn_tip_sized(icons::CLOSE, l::ICON_S, l::ICON_BTN_S, "Dismiss", (k > 0.0).then_some(Msg::NotifRemove(id)), content_alpha(k) * a, false)).width(Length::Fill).height(Length::Fill).align_x(Alignment::End).align_y(Alignment::Center);
    let tail = container(stack![age, close]).width(Length::Fixed(l::NOTIF_TAIL_W)).height(Length::Fixed(l::ICON_BTN_S));
    let lead = match super::popups::handle(it) {
        Some(h) => iced::widget::image(h).width(Length::Fixed(l::ICON_L)).height(Length::Fixed(l::ICON_L)).opacity(a).into(),
        None => icon(if it.urgent { icons::ALERT } else { icons::MESSAGE }, l::ICON, if it.urgent { t::error(a) } else { t::on_surface_variant(a) }),
    };
    let dx = m.notif_dx(id);
    let fade = (1.0 - (dx.abs() / (2.0 * NOTIF_DRAG_PX)).min(0.6)) * a;
    let seat = Row::new(lead, l::ICON_L).tail(l::NOTIF_TAIL_W, tail.into()).press(it.default_action.then(|| Msg::NotifAct(id, "default".into()))).selected(m.notices.hover == Some(id));
    let r = list_row(seat, &it.summary, &sub, fade);
    let reply = presence(m, Key::NotifReply(id), false, fade, |ra| container(reply_row(m, it, ra)).padding([0.0, l::PAD]).into());
    let body = match action_row(pills(m, it), l::CONTENT_W, fade) {
        Some(actions) => column![r, column![container(actions).padding([0.0, l::PAD]), reply]].spacing(l::GAP_XS),
        None => column![column![r, reply]],
    };
    Hover::new(body, move |over| Msg::HoverNotif(id, over)).into()
}

pub(super) fn pills(m: &Model, it: &Notif) -> Vec<(String, Msg)> {
    let id = it.id;
    let mut acts: Vec<(String, Msg)> = it.actions.iter().map(|(key, label)| (label.clone(), Msg::NotifAct(id, key.clone()))).collect();
    if it.reply.is_some() {
        acts.insert(0, ("Reply".to_string(), Msg::NotifReply(id)));
    }
    let _ = m;
    acts
}
