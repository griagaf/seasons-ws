use std::ops::Range;

use crate::{Drift, Sprite, Window, World};

#[cfg(test)]
mod tests;

const MAX_SPILLS: usize = 64;
const SHAKE_ACCELERATION: f32 = 20_000.0;

struct Spill {
    sprite: Sprite,
    velocity: [f32; 2],
    gravity: f32,
    fade: f32,
}

impl Spill {
    fn new([x, y]: [f32; 2], velocity: [f32; 2], variation: f32) -> Self {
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
            velocity,
            gravity: 130.0,
            fade: 1.0,
        }
    }

    fn falling(position: [f32; 2], height: f32) -> Self {
        let variation = (position[0] * 0.618).fract();
        let velocity = [36.0 * variation - 18.0, 8.0 + 48.0 * variation];
        let mut flake = Self::new(position, velocity, variation);
        flake.sprite.radii = [(height * 0.45).clamp(1.0, 4.0) + variation; 2];
        flake.gravity = 540.0;
        flake.fade = 0.3;
        flake
    }

    fn advance(&mut self, dt: f32) -> bool {
        self.velocity[1] += self.gravity * dt;
        self.sprite.x += self.velocity[0] * dt;
        self.sprite.y += self.velocity[1] * dt;
        self.sprite.opacity -= self.fade * dt;
        self.sprite.opacity > 0.0
    }
}

struct WindowDrift {
    id: usize,
    drift: Drift,
    exposed: Vec<Range<i32>>,
}

pub struct WindowDrifts {
    pub(super) world: World,
    pub(super) drifts: Profiles,
}

impl WindowDrifts {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            world: World::new(width, height),
            drifts: Profiles::new(),
        }
    }

    pub fn sync(&mut self, windows: &[Window]) {
        self.world.sync(windows.iter().copied());
        self.drifts.sync(&self.world);
    }

    pub fn emit(&self, out: &mut Vec<Sprite>) {
        self.drifts.emit(&self.world, out);
    }

    pub fn settle(&mut self, from: [f32; 2], to: [f32; 2]) -> bool {
        self.drifts.settle(&self.world, from, to)
    }
}

#[derive(Default)]
pub(super) struct Profiles {
    profiles: Vec<WindowDrift>,
    spills: Vec<Spill>,
}

impl Profiles {
    pub fn new() -> Self {
        Self {
            profiles: Vec::new(),
            spills: Vec::with_capacity(MAX_SPILLS),
        }
    }

    pub fn sync(&mut self, world: &World) {
        for (used, edge) in world.edges().iter().enumerate() {
            let window = edge.window;
            if let Some(position) = self.profiles[used..].iter().position(|p| p.id == window.id) {
                self.profiles.swap(used, used + position);
            } else {
                self.profiles.push(WindowDrift {
                    id: window.id,
                    drift: Drift::new(world.size()[0]),
                    exposed: Vec::new(),
                });
                let last = self.profiles.len() - 1;
                self.profiles.swap(used, last);
            }
            let profile = &mut self.profiles[used];
            profile.exposed.clone_from(&edge.exposed);
            profile.drift.set_edge(window.support(), window.bounds.top);
            profile.drift.corner = window.corner;
            profile.drift.phase = (window.id % 997) as f32;
            if !edge.exposed.is_empty()
                && self.spills.len() < MAX_SPILLS
                && let Some(motion) = world.motion(window.id)
                && motion.acceleration[0].hypot(motion.acceleration[1]) > SHAKE_ACCELERATION
            {
                let [vx, vy] = motion.velocity;
                let transfer = 0.3_f32.min(360.0 / vx.hypot(vy));
                let slots = MAX_SPILLS - self.spills.len();
                profile.drift.shake(edge, slots, |position| {
                    let variation = (position[0] * 0.618).fract();
                    let velocity = [vx * transfer, vy * transfer - 25.0 - 20.0 * variation];
                    self.spills.push(Spill::new(position, velocity, variation));
                });
            }
        }
        self.collapse_removed(world);
    }

    fn collapse_removed(&mut self, world: &World) {
        for mut removed in self.profiles.drain(world.edges().len()..) {
            let slots = MAX_SPILLS - self.spills.len();
            if slots == 0
                || removed.exposed.is_empty()
                || world.windows().iter().any(|w| w.id == removed.id)
            {
                continue;
            }
            removed
                .drift
                .collapse(&removed.exposed, slots, |position, height| {
                    self.spills.push(Spill::falling(position, height));
                });
        }
    }

    pub fn emit(&self, world: &World, out: &mut Vec<Sprite>) {
        for (profile, edge) in self.profiles.iter().zip(world.edges()).rev() {
            for segment in &edge.exposed {
                profile.drift.emit_segment(segment.clone(), out);
            }
        }
        out.extend(self.spills.iter().map(|spill| spill.sprite));
    }

    pub(super) fn smooth(&mut self, world: &World, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let bottom = world.size()[1] as f32;
        self.spills.retain_mut(|spill| {
            spill.advance(dt) && spill.sprite.y - spill.sprite.radii[1] < bottom
        });
        for (profile, edge) in self.profiles.iter_mut().zip(world.edges()) {
            if !edge.exposed.is_empty() {
                profile.drift.smooth(dt);
            }
        }
    }

    /// Deposits at the first exposed crossing. Returns true if the flake should respawn.
    pub fn settle(&mut self, world: &World, from: [f32; 2], to: [f32; 2]) -> bool {
        let contact = self
            .profiles
            .iter_mut()
            .zip(world.edges())
            .filter_map(|(profile, edge)| {
                let (fraction, x, span) = edge.crossing(from, to)?;
                Some((fraction, x, span, profile, edge))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0));
        let Some((_, x, span, profile, edge)) = contact else {
            return false;
        };
        let drift = &mut profile.drift;
        if !drift.deposit(x) || drift.covers_width() {
            return false;
        }
        if self.spills.len() < MAX_SPILLS
            && let Some((origin, y)) = drift.overflow(x, span)
            && edge.free[usize::from(origin > x)]
        {
            let variation = (x + self.spills.len() as f32 * 0.618).fract();
            let outward = (origin - x).signum();
            let velocity = [outward * (12.0 + 14.0 * variation), 4.0 + 9.0 * variation];
            self.spills
                .push(Spill::new([origin, y], velocity, variation));
        }
        true
    }
}
