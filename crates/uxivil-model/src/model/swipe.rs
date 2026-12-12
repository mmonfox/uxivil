use super::*;

const SLIDE_TAU: f32 = 0.05;

#[derive(Debug, Clone)]
pub struct Swipe<K> {
    drag: Option<(K, f32, f32)>,
    slide: Option<(K, Chase, f32)>,
}

impl<K> Default for Swipe<K> {
    fn default() -> Self {
        Self { drag: None, slide: None }
    }
}

impl<K: Clone + PartialEq> Swipe<K> {
    pub fn dx(&self, k: &K) -> f32 {
        if let Some((d, _, dx)) = &self.drag {
            if d == k {
                return *dx;
            }
        }
        match &self.slide {
            Some((d, c, _)) if d == k => c.get(),
            _ => 0.0,
        }
    }

    pub(super) fn start(&mut self, k: K, x: f32) {
        self.drag = Some((k, x, 0.0));
        self.slide = None;
    }

    pub(super) fn moved(&mut self, x: f32) {
        if let Some((_, press, dx)) = &mut self.drag {
            *dx = x - *press;
        }
    }

    pub(super) fn end(&mut self, scale: f32, far_enough: f32, fly: f32) -> Option<(K, bool)> {
        let (k, _, dx) = self.drag.take()?;
        let gone = dx.abs() >= far_enough;
        let target = if gone { dx.signum() * fly } else { 0.0 };
        if gone || dx != 0.0 {
            self.slide = Some((k.clone(), Chase::new(dx, tau(scale, SLIDE_TAU)), target));
        }
        Some((k, gone))
    }

    pub(super) fn step(&mut self, dt: f32) {
        let Some((_, c, target)) = &mut self.slide else { return };
        let target = *target;
        c.step(target, dt);
        if matches!(&self.slide, Some((_, c, t)) if !c.moving(*t)) {
            self.slide = None;
        }
    }

    pub(super) fn rescale(&mut self, scale: f32) {
        if let Some((_, c, _)) = &mut self.slide {
            c.set_tau(tau(scale, SLIDE_TAU));
        }
    }

    pub(super) fn sliding(&self) -> bool {
        self.slide.is_some()
    }
}
