use super::*;

#[derive(Debug, Clone, Default)]
pub struct WallPick {
    pub black: Option<wallpaper::Wall>,
    pub list: Vec<wallpaper::Wall>,
    pub current: Option<std::path::PathBuf>,
}

impl Model {
    pub(super) fn walls_loaded(&mut self, black: Option<wallpaper::Wall>, list: Vec<wallpaper::Wall>, current: Option<std::path::PathBuf>, fx: &mut Vec<Effect>) {
        self.wall.black = black;
        self.wall.list = list;
        self.resample_wallpaper(current, fx);
    }

    pub(super) fn wall_dir_picked(&mut self, dir: Option<std::path::PathBuf>, fx: &mut Vec<Effect>) {
        let Some(d) = dir else { return };
        self.settings.cfg.wallpaper_dir = d.to_string_lossy().into_owned();
        fx.push(Effect::Run(Action::SetWallDir(d)));
        fx.push(Effect::Run(Action::LoadWalls));
    }

    pub(super) fn wall_pick(&mut self, p: std::path::PathBuf, now: Instant, fx: &mut Vec<Effect>) {
        self.island.touch(now);
        self.resample_wallpaper(Some(p.clone()), fx);
        fx.push(Effect::Run(Action::SetWall(p)));
    }

    fn resample_wallpaper(&mut self, current: Option<std::path::PathBuf>, fx: &mut Vec<Effect>) {
        if self.wall.current == current {
            return;
        }
        self.wall.current = current.clone();
        if let Some(path) = current {
            fx.push(Effect::Run(Action::SampleWallpaperAccent(path)));
        }
    }

    pub(super) fn wallpaper_accent_sampled(&mut self, accent: u8, now: Instant, fx: &mut Vec<Effect>) {
        if self.settings.wallpaper_accent == accent {
            return;
        }
        self.settings.wallpaper_accent = accent;
        if self.settings.cfg.accent == uxivil_core::config::ACCENT_WALLPAPER {
            self.retheme(now, fx);
        }
    }
}
