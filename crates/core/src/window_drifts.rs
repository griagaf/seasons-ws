use std::ops::Range;

use crate::{Drift, Sprite, Window};

struct WindowDrift {
    id: usize,
    drift: Drift,
    exposed: Vec<Range<i32>>,
}

pub struct WindowDrifts {
    size: [i32; 2],
    profiles: Vec<WindowDrift>,
}

impl WindowDrifts {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            size: [
                width.min(i32::MAX as u32) as i32,
                height.min(i32::MAX as u32) as i32,
            ],
            profiles: Vec::new(),
        }
    }

    /// Updates profiles from a front-to-back snapshot in overlay-local physical pixels.
    pub fn sync(&mut self, windows: &[Window]) {
        let mut used = 0;
        for (index, window) in windows.iter().enumerate() {
            let support = window.support();
            let clip = window.bounds.top_edge(self.size);
            if support.start.max(clip.start) >= support.end.min(clip.end) {
                continue;
            }
            if let Some(position) = self.profiles[used..].iter().position(|p| p.id == window.id) {
                self.profiles.swap(used, used + position);
            } else {
                self.profiles.push(WindowDrift {
                    id: window.id,
                    drift: Drift::new(self.size[0] as u32),
                    exposed: Vec::new(),
                });
                let last = self.profiles.len() - 1;
                self.profiles.swap(used, last);
            }
            let profile = &mut self.profiles[used];
            profile.drift.set_edge(support, window.bounds.top);
            profile.drift.corner = window.corner;
            profile.drift.phase = (window.id % 997) as f32;
            window.exposed_top(self.size, &windows[..index], &mut profile.exposed);
            used += 1;
        }
        self.profiles.truncate(used);
    }

    pub fn emit(&self, out: &mut Vec<Sprite>) {
        for profile in self.profiles.iter().rev() {
            for segment in &profile.exposed {
                profile.drift.emit_segment(segment.clone(), out);
            }
        }
    }

    pub(super) fn smooth(&mut self, dt: f32) {
        for profile in &mut self.profiles {
            if !profile.exposed.is_empty() {
                profile.drift.smooth(dt);
            }
        }
    }

    /// Deposits at the first exposed crossing. Returns true if the flake should respawn.
    pub fn settle(&mut self, from: [f32; 2], to: [f32; 2]) -> bool {
        self.profiles
            .iter_mut()
            .filter_map(|profile| {
                let (fraction, x) = profile.drift.crossing(from, to)?;
                let visible = profile.exposed.iter().any(|span| {
                    (f64::from(span.start)..f64::from(span.end)).contains(&f64::from(x))
                });
                visible.then_some((fraction, x, &mut profile.drift))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0))
            .is_some_and(|(_, x, drift)| drift.deposit(x) && !drift.covers_width())
    }
}
