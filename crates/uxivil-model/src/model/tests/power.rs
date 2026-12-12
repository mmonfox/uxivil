use super::super::*;
use super::support::*;

#[test]
fn lock_is_offered_only_once_a_locker_is_actually_on_the_machine() {
    let mut m = model();
    assert!(!m.power_available(PowerAction::Lock), "nothing said a locker exists yet");
    for act in [PowerAction::Sleep, PowerAction::Restart, PowerAction::PowerOff] {
        assert!(m.power_available(act), "{act:?} needs no external tool");
    }
    m.caps.lock = true;
    assert!(m.power_available(PowerAction::Lock));
}
