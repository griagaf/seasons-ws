use seasons_core::{Region, Sprite};
use seasons_platform::MoldKey;

#[derive(Default)]
pub(super) enum Gesture {
    #[default]
    Blocked,
    Ready,
    Rolling(usize),
}

impl Gesture {
    pub fn sample(&mut self, key: MoldKey, point: Option<[i32; 2]>, dt: f32) -> Option<[i32; 2]> {
        match key {
            MoldKey::Released => *self = Self::Ready,
            MoldKey::Cancelled => *self = Self::Blocked,
            MoldKey::Held if point.is_none() || dt > 0.1 => *self = Self::Blocked,
            MoldKey::Held if !matches!(self, Self::Blocked) => return point,
            MoldKey::Held => {}
        }
        None
    }

    pub fn local(
        &self,
        point: Option<[i32; 2]>,
        monitor: usize,
        origin: [i32; 2],
    ) -> Option<[f32; 2]> {
        if matches!(self, Self::Blocked)
            || matches!(self, Self::Rolling(owner) if *owner != monitor)
        {
            return None;
        }
        let [x, y] = point?;
        Some([x as f32 - origin[0] as f32, y as f32 - origin[1] as f32])
    }

    pub fn contact(&mut self, monitor: usize, active: bool) {
        if active {
            *self = Self::Rolling(monitor);
        } else if matches!(self, Self::Rolling(owner) if *owner == monitor) {
            *self = Self::Blocked;
        }
    }
}

pub(super) fn marker([x, y]: [f32; 2], out: &mut Vec<Sprite>) {
    let y = if y > 24.0 { y - 18.0 } else { y + 18.0 };
    for (radius, tint) in [(6.0, [18, 83, 164]), (3.5, [175, 248, 255])] {
        out.push(Sprite {
            x,
            y,
            radii: [radius; 2],
            region: Region::Light,
            tint,
            ..Sprite::default()
        });
    }
}
