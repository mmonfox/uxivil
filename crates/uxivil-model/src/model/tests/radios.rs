use super::support::*;
use super::super::*;

fn ap(ssid: &str) -> network::Ap {
    network::Ap { ssid: ssid.to_string(), ..Default::default() }
}

#[test]
fn turning_wifi_off_shows_it_off_at_once_asks_the_system_and_says_so() {
    let mut m = model();
    m.update(Msg::Net(network::Network { wifi_enabled: true, ..Default::default() }), at(0));
    let fx = m.update(Msg::SetWifi(false), at(10));
    assert!(!m.net.wifi_enabled, "the switch does not wait for the system to answer");
    assert!(m.radios.sw_wifi.active(), "and it travels rather than jumping");
    assert_eq!(runs(&fx), vec![Action::SetWifi(false)]);
    assert_eq!(m.prompt.toast_text, "Wi-Fi off");
    let fx = m.update(Msg::SetWifi(true), at(20));
    assert_eq!(runs(&fx), vec![Action::SetWifi(true)]);
    assert_eq!(m.prompt.toast_text, "Wi-Fi on");
}

#[test]
fn a_sample_is_the_truth_about_the_radio_except_while_we_are_joining_a_network() {
    let mut m = model();
    m.update(Msg::Net(network::Network { wifi_enabled: true, aps: vec![ap("home")], ..Default::default() }), at(0));
    m.update(Msg::SetWifi(false), at(10));
    m.update(Msg::Net(network::Network { wifi_enabled: true, ..Default::default() }), at(20));
    assert!(m.net.wifi_enabled, "a sample that disagrees with the switch wins");

    m.update(Msg::Net(network::Network { wifi_enabled: true, aps: vec![ap("home")], ..Default::default() }), at(30));
    m.update(Msg::PickAp(0), at(31));
    assert_eq!(m.radios.wifi_busy.as_deref(), Some("home"));
    m.update(Msg::Net(network::Network { wifi_enabled: false, ..Default::default() }), at(32));
    assert!(m.net.wifi_enabled, "a sample taken mid-join never claims the radio went away under us");
}

#[test]
fn airplane_mode_and_night_light_each_ask_once_and_only_one_of_them_speaks() {
    let mut m = model();
    let fx = m.update(Msg::SetAir(true), at(0));
    assert!(m.air.on);
    assert_eq!(runs(&fx), vec![Action::SetAirplane(true)]);
    assert_eq!(m.prompt.toast_text, "Airplane mode on");
    let fx = m.update(Msg::SetNight(true), at(10));
    assert!(m.radios.night);
    assert_eq!(runs(&fx), vec![Action::SetNight(true)]);
    assert_eq!(m.prompt.toast_text, "Airplane mode on", "a night light nobody asked about does not announce itself");
}

#[test]
fn a_device_being_joined_is_marked_busy_until_the_answer_comes_back() {
    let mut m = model();
    let fx = m.update(Msg::BtConnect("/dev/aa".into()), at(0));
    assert_eq!(m.radios.bt_busy.as_deref(), Some("/dev/aa"), "the row it is working on is known while it works");
    assert_eq!(runs(&fx), vec![Action::BtConnect("/dev/aa".to_string())]);
    m.update(Msg::BtResult(None), at(10));
    assert_eq!(m.radios.bt_busy, None);
    assert!(m.prompt.toast_text.is_empty(), "a connection that worked says nothing");
    m.update(Msg::BtConnect("/dev/aa".into()), at(20));
    m.update(Msg::BtResult(Some("Device unreachable".into())), at(30));
    assert_eq!(m.radios.bt_busy, None, "and one that failed stops working too");
    assert_eq!(m.prompt.toast_text, "Device unreachable");
}

#[test]
fn a_vpn_shows_its_new_state_before_the_system_confirms_it() {
    let mut m = model();
    m.update(Msg::Net(network::Network { vpns: vec![network::Vpn { name: "work".into(), active: false }], ..Default::default() }), at(0));
    let fx = m.update(Msg::SetVpn("work".into(), true), at(10));
    assert!(m.net.vpns[0].active);
    assert_eq!(runs(&fx), vec![Action::SetVpn("work".to_string(), true)]);
    let fx = m.update(Msg::SetVpn("nowhere".into(), true), at(20));
    assert_eq!(runs(&fx), vec![Action::SetVpn("nowhere".to_string(), true)], "a name we do not know is still passed on");
}
