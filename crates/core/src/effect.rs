use std::time::Duration;

use crate::{CursorPath, Snow, Sprite, Window, World};

pub trait Effect {
    fn on_windows(&mut self, _world: &World) {}
    fn mold(&mut self, _world: &World, _point: Option<[f32; 2]>) -> bool {
        false
    }
    fn toss(&mut self, _velocity: [f32; 2]) {}
    fn update(&mut self, dt: f32, world: &World);
    fn emit(&self, world: &World, out: &mut Vec<Sprite>);
}

pub struct Effects {
    world: World,
    layers: Vec<Box<dyn Effect>>,
}

impl Effects {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            world: World::new(width, height),
            layers: vec![Box::new(Snow::new(width, height))],
        }
    }

    pub fn add(&mut self, mut effect: impl Effect + 'static) {
        effect.on_windows(&self.world);
        self.layers.push(Box::new(effect));
    }

    pub fn sync(&mut self, windows: impl IntoIterator<Item = Window>) {
        self.sync_at(windows, Duration::ZERO);
    }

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

    pub fn frame(&mut self, dt: f32, out: &mut Vec<Sprite>) {
        self.frame_with_cursor(dt, None, out);
    }

    pub fn frame_with_cursor(
        &mut self,
        dt: f32,
        cursor: Option<CursorPath>,
        out: &mut Vec<Sprite>,
    ) {
        self.world.cursor = cursor;
        out.clear();
        for effect in &mut self.layers {
            effect.update(dt, &self.world);
            effect.emit(&self.world, out);
        }
        self.world.cursor = None;
    }
}
