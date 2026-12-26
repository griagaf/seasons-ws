use crate::{Snow, Sprite, Window, World};

pub trait Effect {
    fn on_windows(&mut self, _world: &World) {}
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
        self.world.sync(windows);
        for effect in &mut self.layers {
            effect.on_windows(&self.world);
        }
    }

    pub fn frame(&mut self, dt: f32, out: &mut Vec<Sprite>) {
        out.clear();
        for effect in &mut self.layers {
            effect.update(dt, &self.world);
            effect.emit(&self.world, out);
        }
    }
}
