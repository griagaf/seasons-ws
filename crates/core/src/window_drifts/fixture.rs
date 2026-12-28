//! Test fixture for depositing deterministic snow without advancing time.

use super::WindowSnow;
use crate::{Sprite, Window, World};
use std::time::Duration;

pub(crate) struct WindowDrifts {
    pub(crate) world: World,
    pub(crate) drifts: WindowSnow,
}

impl WindowDrifts {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            world: World::new(width, height),
            drifts: WindowSnow::new(),
        }
    }

    pub fn sync(&mut self, windows: &[Window]) {
        self.world.sync_at(windows.iter().copied(), Duration::ZERO);
        self.drifts.sync(&self.world);
    }

    pub fn emit(&self, out: &mut Vec<Sprite>) {
        let batch = crate::SpriteBuffer::default();
        let batch = self.drifts.emit(&self.world, batch);
        out.extend(batch.into_vec());
    }

    pub fn settle(&mut self, from: [f32; 2], to: [f32; 2]) -> bool {
        self.drifts.settle(&self.world, from, to)
    }
}
