
use std::collections::HashMap;
use tokio::sync::Mutex;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::Connection;

pub type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

pub fn property<T: TryFrom<OwnedValue>>(props: &HashMap<String, OwnedValue>, name: &str) -> Option<T> {
    props.get(name).and_then(|v| v.try_clone().ok()).and_then(|v| T::try_from(v).ok())
}

type Slot = Mutex<Option<Connection>>;

static SESSION: Slot = Mutex::const_new(None);
static SYSTEM: Slot = Mutex::const_new(None);

async fn kept(slot: &'static Slot, open: impl std::future::Future<Output = zbus::Result<Connection>>) -> Option<Connection> {
    let mut held = slot.lock().await;
    if let Some(conn) = held.as_ref() {
        return Some(conn.clone());
    }
    let conn = open.await.ok()?;
    *held = Some(conn.clone());
    Some(conn)
}

pub async fn session() -> Option<Connection> {
    kept(&SESSION, Connection::session()).await
}

pub async fn system() -> Option<Connection> {
    kept(&SYSTEM, Connection::system()).await
}

fn broken(e: &zbus::Error) -> bool {
    matches!(e, zbus::Error::InputOutput(_) | zbus::Error::Handshake(_))
}

pub async fn forget_broken_session(e: &zbus::Error) {
    if broken(e) {
        *SESSION.lock().await = None;
    }
}

pub async fn forget_broken_system(e: &zbus::Error) {
    if broken(e) {
        *SYSTEM.lock().await = None;
    }
}

pub fn signals() -> zbus::MatchRuleBuilder<'static> {
    zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal)
}

pub async fn watch(conn: &Connection, rules: Vec<zbus::MatchRule<'static>>, settle: std::time::Duration, worth: impl Fn(&zbus::Message) -> bool, wake: impl Fn()) {
    use zbus::export::futures_util::stream::{select_all, StreamExt};
    let mut streams = Vec::new();
    for rule in rules {
        match zbus::MessageStream::for_match_rule(rule, conn, Some(32)).await {
            Ok(stream) => streams.push(stream),
            Err(e) => {
                tracing::warn!(%e, "a signal rule was refused; that poll is on its own");
                return;
            }
        }
    }
    let mut heard = select_all(streams);
    let mut said = std::time::Instant::now() - settle;
    while let Some(Ok(msg)) = heard.next().await {
        if worth(&msg) && said.elapsed() >= settle {
            said = std::time::Instant::now();
            wake();
        }
    }
}

pub fn name_gone(msg: &zbus::Message) -> Option<(String, bool)> {
    msg.body().deserialize::<(String, String, String)>().ok().map(|(name, _, now)| (name, now.is_empty()))
}

pub fn said_by(msg: &zbus::Message) -> (String, String) {
    let head = msg.header();
    let name = |o: Option<&dyn std::fmt::Display>| o.map(|d| d.to_string()).unwrap_or_default();
    (name(head.interface().map(|i| i as &dyn std::fmt::Display)), name(head.member().map(|m| m as &dyn std::fmt::Display)))
}

pub fn claimed(answer: zbus::Result<zbus::fdo::RequestNameReply>) -> zbus::Result<zbus::fdo::RequestNameReply> {
    match answer {
        Err(zbus::Error::NameTaken) => Ok(zbus::fdo::RequestNameReply::Exists),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_that_is_not_there_is_not_a_connection_that_is_broken() {
        let missing = zbus::Error::MethodError("org.freedesktop.DBus.Error.ServiceUnknown".try_into().expect("a name"), None, zbus::message::Message::method("/", "Nothing").expect("a builder").build(&()).expect("a message"));
        assert!(!broken(&missing), "bluez being absent must not make us open a new connection every poll");
        let gone = zbus::Error::InputOutput(std::sync::Arc::new(std::io::Error::from(std::io::ErrorKind::BrokenPipe)));
        assert!(broken(&gone), "a pipe that broke is worth a fresh connection");
    }

    #[tokio::test]
    async fn the_same_connection_comes_back_until_it_is_forgotten() {
        let Some(first) = session().await else { return };
        let again = session().await.expect("the kept one");
        assert_eq!(first.unique_name(), again.unique_name(), "one connection, handed out twice");
        *SESSION.lock().await = None;
        let fresh = session().await.expect("a new one");
        assert_ne!(first.unique_name(), fresh.unique_name(), "a forgotten connection is opened again");
    }

    #[test]
    fn a_name_held_elsewhere_is_an_answer_and_every_other_failure_stays_one() {
        use zbus::fdo::RequestNameReply;
        assert_eq!(claimed(Err(zbus::Error::NameTaken)).ok(), Some(RequestNameReply::Exists), "zbus says a held name through its error, and the caller's arm for someone else holding it has to run");
        assert_eq!(claimed(Ok(RequestNameReply::PrimaryOwner)).ok(), Some(RequestNameReply::PrimaryOwner));
        assert_eq!(claimed(Ok(RequestNameReply::InQueue)).ok(), Some(RequestNameReply::InQueue));
        assert!(claimed(Err(zbus::Error::Unsupported)).is_err(), "a claim that failed for any other reason is still a failure");
    }

    #[tokio::test]
    async fn a_name_another_connection_holds_comes_back_as_held_elsewhere_on_a_real_bus() {
        use zbus::fdo::{RequestNameFlags, RequestNameReply};
        let (Ok(holder), Ok(latecomer)) = (Connection::session().await, Connection::session().await) else { return };
        let name = format!("org.uxivil.Claim.P{}", std::process::id());
        let flags = || [RequestNameFlags::DoNotQueue].into_iter().collect();
        let first = claimed(holder.request_name_with_flags(name.as_str(), flags()).await).expect("a free name");
        assert_eq!(first, RequestNameReply::PrimaryOwner);
        let second = claimed(latecomer.request_name_with_flags(name.as_str(), flags()).await);
        assert_eq!(second.ok(), Some(RequestNameReply::Exists), "a name another process holds is answered, so the caller can host against it instead of retrying for ever");
    }
}
