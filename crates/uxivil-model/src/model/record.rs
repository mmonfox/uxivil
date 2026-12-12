use super::*;

#[derive(Debug, Clone, Default)]
pub struct Recording {
    pub on: bool,
}

impl Model {
    pub(super) fn record(&mut self, on: bool, now: Instant, fx: &mut Vec<Effect>) {
        if on == self.rec.on {
            return;
        }
        match on {
            true => self.hidden_action(Action::RecordStart, now, fx),
            false => fx.push(Effect::Run(Action::RecordStop)),
        }
    }

    pub(super) fn record_started(&mut self, started: Result<std::path::PathBuf, String>, now: Instant, fx: &mut Vec<Effect>) {
        match started {
            Ok(_) => self.rec.on = true,
            Err(why) if why.is_empty() => {}
            Err(why) => self.toast(&why, now, fx),
        }
    }

    pub(super) fn record_stopped(&mut self, saved: Option<std::path::PathBuf>, fx: &mut Vec<Effect>) {
        self.rec.on = false;
        if let Some(path) = saved {
            fx.push(Effect::Run(Action::Notify("Screen recording saved".into(), path.display().to_string())));
        }
    }
}
