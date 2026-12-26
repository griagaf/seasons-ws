use std::ops::Range;

use crate::{Drift, Sprite, Window};

const MAX_SPILLS: usize = 64;

struct Spill {
    sprite: Sprite,
    velocity: [f32; 2],
}

impl Spill {
    fn new([x, y]: [f32; 2], impact: f32, variation: f32) -> Self {
        let outward = (x - impact).signum();
        let radius = 1.4 + variation;
        Self {
            sprite: Sprite {
                x,
                y,
                radii: [radius; 2],
                opacity: 0.75,
                profile: None,
                ..Sprite::default()
            },
            velocity: [outward * (12.0 + 14.0 * variation), 4.0 + 9.0 * variation],
        }
    }

    fn advance(&mut self, dt: f32) -> bool {
        self.velocity[1] += 130.0 * dt;
        self.sprite.x += self.velocity[0] * dt;
        self.sprite.y += self.velocity[1] * dt;
        self.sprite.opacity -= dt;
        self.sprite.opacity > 0.0
    }
}

struct WindowDrift {
    id: usize,
    drift: Drift,
    exposed: Vec<Range<i32>>,
    free: [bool; 2],
}

pub struct WindowDrifts {
    size: [i32; 2],
    profiles: Vec<WindowDrift>,
    spills: Vec<Spill>,
}

impl WindowDrifts {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            size: [
                width.min(i32::MAX as u32) as i32,
                height.min(i32::MAX as u32) as i32,
            ],
            profiles: Vec::new(),
            spills: Vec::with_capacity(MAX_SPILLS),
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
                    free: [false; 2],
                });
                let last = self.profiles.len() - 1;
                self.profiles.swap(used, last);
            }
            let profile = &mut self.profiles[used];
            profile.free = [support.start, support.end].map(|end| {
                (1..self.size[0]).contains(&end)
                    && !windows[..index].iter().any(|front| {
                        let rect = front.bounds;
                        (rect.top..rect.bottom).contains(&window.bounds.top)
                            && (rect.left..=rect.right).contains(&end)
                    })
            });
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
        out.extend(self.spills.iter().map(|spill| spill.sprite));
    }

    pub(super) fn smooth(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.spills.retain_mut(|spill| spill.advance(dt));
        for profile in &mut self.profiles {
            if !profile.exposed.is_empty() {
                profile.drift.smooth(dt);
            }
        }
    }

    /// Deposits at the first exposed crossing. Returns true if the flake should respawn.
    pub fn settle(&mut self, from: [f32; 2], to: [f32; 2]) -> bool {
        let contact = self
            .profiles
            .iter_mut()
            .filter_map(|profile| {
                let (fraction, x) = profile.drift.crossing(from, to)?;
                let span = profile.exposed.iter().find(|span| {
                    (f64::from(span.start)..f64::from(span.end)).contains(&f64::from(x))
                })?;
                Some((fraction, x, span.clone(), profile))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0));
        let Some((_, x, span, profile)) = contact else {
            return false;
        };
        let drift = &mut profile.drift;
        if !drift.deposit(x) || drift.covers_width() {
            return false;
        }
        if self.spills.len() < MAX_SPILLS
            && let Some((origin, y)) = drift.overflow(x, span)
            && profile.free[usize::from(origin > x)]
        {
            let variation = (x + self.spills.len() as f32 * 0.618).fract();
            self.spills.push(Spill::new([origin, y], x, variation));
        }
        true
    }
}
