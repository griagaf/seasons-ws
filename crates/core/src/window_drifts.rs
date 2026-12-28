use std::ops::Range;

use crate::{Drift, Edge, Sprite, Window, World};

mod balls;

#[cfg(test)]
mod tests;

const BASE_RADIUS_PX: f32 = 1.4;
const INITIAL_OPACITY: f32 = 0.75;
const SPILL_TINT: [u8; 3] = [229, 241, 255];
const VARIATION_PER_PX: f32 = 0.618;
const FALL_SPREAD_PX_PER_SEC: f32 = 36.0;
const FALL_MIN_PX_PER_SEC: f32 = 8.0;
const FALL_RANGE_PX_PER_SEC: f32 = 48.0;
const HEIGHT_TO_RADIUS: f32 = 0.45;
const MIN_RADIUS_PX: f32 = 1.0;
const MAX_RADIUS_PX: f32 = 4.0;
const GRAVITY_PX_PER_SEC2: f32 = 540.0;
const FADE_PER_SEC: f32 = 0.3;
const DUST_GRAVITY_PX_PER_SEC2: f32 = 130.0;
const DUST_FADE_PER_SEC: f32 = 1.0;
const WINDOW_TRANSFER: f32 = 0.3;
const MAX_TRANSFER_PX_PER_SEC: f32 = 360.0;
const LIFT_PX_PER_SEC: f32 = 25.0;
const LIFT_RANGE_PX_PER_SEC: f32 = 20.0;
const SLIDE_PX_PER_SEC: f32 = 12.0;
const SLIDE_RANGE_PX_PER_SEC: f32 = 14.0;
const DROP_PX_PER_SEC: f32 = 4.0;
const DROP_RANGE_PX_PER_SEC: f32 = 9.0;
const MAX_SPILLS: usize = 64;
const SHAKE_ACCELERATION: f32 = 20_000.0;

struct Spill {
    sprite: Sprite,
    velocity: [f32; 2],
    landing: Option<Landing>,
    pile_area: f32,
}

struct Landing {
    ignore: Option<usize>,
}

impl Spill {
    fn new([x, y]: [f32; 2], velocity: [f32; 2], variation: f32) -> Self {
        let radius = BASE_RADIUS_PX + variation;
        Self {
            sprite: Sprite {
                x,
                y,
                radii: [radius; 2],
                opacity: INITIAL_OPACITY,
                tint: SPILL_TINT,
                profile: None,
                ..Sprite::default()
            },
            velocity,
            landing: None,
            pile_area: 0.0,
        }
    }

    fn falling(position: [f32; 2], height: f32) -> Self {
        let variation = (position[0] * VARIATION_PER_PX).fract();
        let velocity = [
            FALL_SPREAD_PX_PER_SEC * variation - FALL_SPREAD_PX_PER_SEC / 2.0,
            FALL_MIN_PX_PER_SEC + FALL_RANGE_PX_PER_SEC * variation,
        ];
        let mut flake = Self::new(position, velocity, variation);
        flake.sprite.radii =
            [(height * HEIGHT_TO_RADIUS).clamp(MIN_RADIUS_PX, MAX_RADIUS_PX) + variation; 2];
        flake.landing = Some(Landing { ignore: None });
        flake
    }

    fn advance(&mut self, dt: f32) -> bool {
        let (gravity, fade) = if self.landing.is_some() {
            (GRAVITY_PX_PER_SEC2, FADE_PER_SEC)
        } else {
            (DUST_GRAVITY_PX_PER_SEC2, DUST_FADE_PER_SEC)
        };
        self.velocity[1] += gravity * dt;
        self.sprite.x += self.velocity[0] * dt;
        self.sprite.y += self.velocity[1] * dt;
        self.sprite.opacity -= fade * dt;
        self.sprite.opacity > 0.0
    }
}

struct WindowDrift {
    id: usize,
    drift: Drift,
    exposed: Vec<Range<i32>>,
}

fn first_contact<'a>(
    profiles: &'a mut [WindowDrift],
    world: &'a World,
    [from, to]: [[f32; 2]; 2],
    landing: &Landing,
) -> Option<(f32, Range<i32>, &'a mut Drift, &'a Edge)> {
    let (_, x, span, drift, edge) = profiles
        .iter_mut()
        .zip(world.edges())
        .filter_map(|(profile, edge)| {
            if landing.ignore == Some(profile.id) {
                return None;
            }
            let (fraction, x, span) = edge.crossing(from, to)?;
            Some((fraction, x, span, &mut profile.drift, edge))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))?;
    Some((x, span, drift, edge))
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
    balls: Vec<balls::Ball>,
    active: Option<usize>,
    grip_y: f32,
    cancelled: bool,
}

impl Profiles {
    pub fn new() -> Self {
        Self {
            profiles: Vec::new(),
            spills: Vec::with_capacity(MAX_SPILLS),
            balls: Vec::with_capacity(balls::LIMIT),
            active: None,
            grip_y: 0.0,
            cancelled: false,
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
                let transfer = WINDOW_TRANSFER.min(MAX_TRANSFER_PX_PER_SEC / vx.hypot(vy));
                let slots = MAX_SPILLS - self.spills.len();
                profile.drift.shake(edge, slots, |position| {
                    let variation = (position[0] * VARIATION_PER_PX).fract();
                    let velocity = [
                        vx * transfer,
                        vy * transfer - LIFT_PX_PER_SEC - LIFT_RANGE_PX_PER_SEC * variation,
                    ];
                    self.spills.push(Spill::new(position, velocity, variation));
                });
            }
        }
        self.collapse_removed(world);
        self.sync_balls(world);
    }

    pub fn sweep(&mut self, world: &World, velocity: [f32; 2], touches: impl Fn([f32; 2]) -> bool) {
        for (profile, edge) in self.profiles.iter_mut().zip(world.edges()) {
            let slots = MAX_SPILLS - self.spills.len();
            if slots == 0 {
                break;
            }
            if edge.exposed.is_empty() {
                continue;
            }
            let source = profile.id;
            profile
                .drift
                .sweep(edge, slots, &touches, |position, height| {
                    let mut spill = Spill::falling(position, height);
                    spill.velocity = velocity;
                    spill.landing = Some(Landing {
                        ignore: Some(source),
                    });
                    self.spills.push(spill);
                });
        }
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
        self.emit_balls(world, out);
    }

    pub(super) fn smooth(&mut self, world: &World, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.fall(world, dt.min(0.05));
        let bottom = world.size()[1] as f32;
        self.spills.retain_mut(|spill| {
            let from = [spill.sprite.x, spill.sprite.y];
            if !spill.advance(dt) {
                return false;
            }
            let to = [spill.sprite.x, spill.sprite.y];
            if let Some(landing) = &spill.landing
                && let Some((x, span, drift, _)) =
                    first_contact(&mut self.profiles, world, [from, to], landing)
            {
                if spill.pile_area > 0.0 {
                    drift.pile(span, x, spill.pile_area);
                    return false;
                }
                return !drift.deposit(x);
            }
            spill.sprite.y - spill.sprite.radii[1] < bottom
        });
        for (profile, edge) in self.profiles.iter_mut().zip(world.edges()) {
            if !edge.exposed.is_empty() {
                profile.drift.smooth(dt);
            }
        }
    }

    /// Deposits at the first exposed crossing. Returns true if the flake should respawn.
    pub fn settle(&mut self, world: &World, from: [f32; 2], to: [f32; 2]) -> bool {
        let Some((x, span, drift, edge)) = first_contact(
            &mut self.profiles,
            world,
            [from, to],
            &Landing { ignore: None },
        ) else {
            return false;
        };
        if !drift.deposit(x) || drift.covers_width() {
            return false;
        }
        if self.spills.len() < MAX_SPILLS
            && let Some((origin, y)) = drift.overflow(x, span)
            && edge.free[usize::from(origin > x)]
        {
            let variation = (x + self.spills.len() as f32 * VARIATION_PER_PX).fract();
            let outward = (origin - x).signum();
            let velocity = [
                outward * (SLIDE_PX_PER_SEC + SLIDE_RANGE_PX_PER_SEC * variation),
                DROP_PX_PER_SEC + DROP_RANGE_PX_PER_SEC * variation,
            ];
            self.spills
                .push(Spill::new([origin, y], velocity, variation));
        }
        true
    }
}
