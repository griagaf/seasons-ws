use std::time::Duration;

use crate::{CursorPath, Sprite, Window, World};

/// Immutable input shared by all layers for one local simulation step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameInput {
    seconds: f32,
    cursor: Option<CursorPath>,
}

impl FrameInput {
    /// Constructs input from elapsed seconds and a monitor-local physical pixel segment.
    /// Nonpositive or nonfinite intervals pause the simulation and discard the segment.
    #[must_use]
    pub fn new(seconds: f32, cursor: Option<CursorPath>) -> Self {
        if seconds.is_finite() && seconds > 0.0 {
            Self { seconds, cursor }
        } else {
            Self::default()
        }
    }
    /// Elapsed seconds, zero for an interrupted frame.
    #[must_use]
    pub fn seconds(self) -> f32 {
        self.seconds
    }
    /// Motion since the last frame in local physical pixels.
    #[must_use]
    pub fn cursor(self) -> Option<CursorPath> {
        self.cursor
    }
}
/// Simulation layer that owns its evolving state and ordered geometry.
pub trait Effect {
    /// Declares procedural masks on layer creation, in any order.
    fn textures(&self) -> &'static [crate::Mask] {
        &[]
    }

    /// Returns static, language-independent parameter keys in preferred display order.
    fn params(&self) -> &'static [crate::ParamSpec] {
        &[]
    }

    /// Applies a value on this layer's declared grid for the next update.
    /// Returns false for unsupported controls. Call through [`Effects::set_param`] to normalize.
    fn apply(&mut self, _spec: crate::ParamSpec, _value: i32) -> bool {
        false
    }

    /// Receives one immutable snapshot when the visible desktop changes.
    fn on_windows(&mut self, _world: &World) {}
    /// Accesses the optional interaction capability of this layer.
    fn interactive(&mut self) -> Option<&mut dyn Interactive> {
        None
    }
    /// Advances this layer by dt seconds against a shared scene snapshot.
    fn update(&mut self, input: FrameInput, world: &World);
    /// Extra sprites this layer may activate through controls without a scene change.
    fn headroom(&self) -> usize {
        0
    }
    /// Borrows the current layer in draw order until the next update.
    fn sprites(&self) -> &[Sprite];
}

/// Optional drag and release interface for interactive scene layers.
pub trait Interactive {
    /// Returns whether a layer captured the local pointer, or cancels on None.
    fn drag(&mut self, world: &World, point: Option<[f32; 2]>) -> bool;
    /// Releases the capture with the last measured velocity in pixels per second.
    fn release(&mut self, _velocity: [f32; 2]) {}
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

    /// Returns control descriptions for a specific layer, or None for a missing layer.
    #[must_use]
    pub fn params(&self, index: usize) -> Option<&'static [crate::ParamSpec]> {
        self.layers.get(index).map(|effect| effect.params())
    }

    /// Normalizes a setting and returns its applied value, or None for an unsupported control.
    pub fn set_param(&mut self, index: usize, key: &str, value: i32) -> Option<i32> {
        let layer = self.layers.get_mut(index)?;
        let spec = layer.params().iter().find(|spec| spec.key() == key)?;
        let value = spec.normalize(value);
        layer.apply(*spec, value).then_some(value)
    }

    /// Enumerates static mask declarations once when building a presentation target.
    pub fn textures(&self) -> impl Iterator<Item = &'static crate::Mask> + '_ {
        std::iter::once(&crate::masks::POINTER_MASK)
            .chain(self.layers.iter().flat_map(|effect| effect.textures()))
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

    /// Offers a physical pixel position to every interactive layer or cancels capture.
    pub fn mold(&mut self, point: Option<[f32; 2]>) -> bool {
        let mut rolling = false;
        for layer in &mut self.layers {
            if let Some(input) = layer.interactive() {
                rolling |= input.drag(&self.world, point);
            }
        }
        rolling
    }

    /// Releases the held ball using local pixels per second.
    pub fn toss(&mut self, velocity: [f32; 2]) {
        for layer in &mut self.layers {
            if let Some(input) = layer.interactive() {
                input.release(velocity);
            }
        }
    }

    /// Advances one frame in seconds and rebuilds the scene-owned drawing buffer.
    pub fn frame(&mut self, dt: f32, cursor: Option<CursorPath>) {
        let input = FrameInput::new(dt, cursor);
        self.foreground.clear();
        self.direct = self.layers.len() == 1;
        if !self.direct {
            self.foreground
                .reserve(self.frame_capacity().next_power_of_two());
        }
        for effect in &mut self.layers {
            effect.update(input, &self.world);
            if !self.direct {
                self.foreground.append(effect.sprites());
            }
        }
    }

    /// Initial presentation capacity for all layers plus the two pointer quads.
    /// Dynamic geometry such as new desktop surfaces may still require growth.
    #[must_use]
    pub fn frame_capacity(&self) -> usize {
        self.layers
            .iter()
            .map(|layer| layer.sprites().len() + layer.headroom())
            .sum::<usize>()
            + 2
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
            self.foreground
                .reserve(self.frame_capacity().next_power_of_two());
            self.foreground.append(self.layers[0].sprites());
            self.direct = false;
        }
        self.foreground.extend(foreground);
    }
}
