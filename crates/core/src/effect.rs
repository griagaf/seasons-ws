use std::time::Duration;

use crate::{CursorPath, Sprite, Window, World};

/// Simulation layer that owns its evolving state and ordered geometry.
pub trait Effect {
    /// Receives one immutable snapshot when the visible desktop changes.
    fn on_windows(&mut self, _world: &World) {}
    /// Handles rolling at a monitor-local point in pixels. Returns whether captured.
    fn mold(&mut self, _world: &World, _point: Option<[f32; 2]>) -> bool {
        false
    }
    /// Releases captured geometry with a local velocity in pixels per second.
    fn toss(&mut self, _velocity: [f32; 2]) {}
    /// Advances this layer by dt seconds against a shared scene snapshot.
    fn update(&mut self, dt: f32, world: &World);
    /// Borrows the current layer in draw order until the next update.
    fn sprites(&self) -> &[Sprite];
}

/// Ordered set of effect layers and their shared monitor geometry.
pub struct Effects {
    foreground: crate::SpriteBuffer,
    direct: bool,
    world: World,
    layers: Vec<Box<dyn Effect>>,
}

impl Effects {
    #[must_use]
    /// Creates a local scene with layers in painter's order. An empty list draws nothing.
    pub fn new(width: u32, height: u32, mut layers: Vec<Box<dyn Effect>>) -> Self {
        let world = World::new(width, height);
        for layer in &mut layers {
            layer.on_windows(&world);
        }
        Self {
            world,
            foreground: crate::SpriteBuffer::default(),
            direct: false,
            layers,
        }
    }

    /// Appends a layer after synchronizing it to the latest snapshot.
    pub fn add(&mut self, mut effect: impl Effect + 'static) {
        effect.on_windows(&self.world);
        self.layers.push(Box::new(effect));
    }

    /// Replaces windows in front-to-back order at elapsed session time.
    pub fn sync_at(&mut self, windows: impl IntoIterator<Item = Window>, time: Duration) {
        self.world.sync_at(windows, time);
        for effect in &mut self.layers {
            effect.on_windows(&self.world);
        }
    }

    /// Sends a local rolling point or ends the gesture on every layer.
    pub fn mold(&mut self, point: Option<[f32; 2]>) -> bool {
        let mut rolling = false;
        for layer in &mut self.layers {
            rolling |= layer.mold(&self.world, point);
        }
        rolling
    }

    /// Releases the held ball using local pixels per second.
    pub fn toss(&mut self, velocity: [f32; 2]) {
        for layer in &mut self.layers {
            layer.toss(velocity);
        }
    }

    /// Advances one frame in seconds and rebuilds the scene-owned drawing buffer.
    pub fn frame(&mut self, dt: f32, cursor: Option<CursorPath>) {
        self.world.cursor = cursor;
        self.foreground.clear();
        self.direct = self.layers.len() == 1;
        for effect in &mut self.layers {
            effect.update(dt, &self.world);
            if !self.direct {
                self.foreground.append(effect.sprites());
            }
        }
        self.world.cursor = None;
    }

    /// Borrows the current frame in painter's order until the next mutation.
    #[must_use]
    pub fn sprites(&self) -> &[Sprite] {
        if self.direct {
            self.layers[0].sprites()
        } else {
            self.foreground.as_slice()
        }
    }

    /// Appends transient foreground geometry after all effect layers.
    pub fn overlay(&mut self, foreground: impl IntoIterator<Item = Sprite>) {
        if self.direct {
            self.foreground.append(self.layers[0].sprites());
            self.direct = false;
        }
        self.foreground.extend(foreground);
    }
}
