use super::*;
use crate::Rect;

fn window(id: usize, top: i32) -> Window {
    Window {
        id,
        corner: 0,
        bounds: Rect {
            left: 10,
            top,
            right: 130,
            bottom: top + 50,
        },
    }
}

fn loaded() -> (World, Profiles) {
    let mut world = World::new(200, 400);
    world.sync([window(1, 50)]);
    let mut scene = Profiles::new();
    scene.sync(&world);
    for x in (10..130).step_by(6) {
        for _ in 0..8 {
            assert!(scene.profiles[0].drift.deposit(x as f32));
        }
    }
    (world, scene)
}

#[test]
fn rolling_grows_rotates_and_can_resume_on_an_empty_track() {
    let (world, mut scene) = loaded();
    assert!(!scene.mold(&world, Some([13., 51.])));
    assert!(scene.mold(&world, Some([13., 49.])));
    let seed = scene.balls[0].sprite;
    assert!(scene.mold(&world, Some([73., 49.])));
    let grown = scene.balls[0].sprite;
    assert!(grown.radii[0] > seed.radii[0]);
    assert!(grown.rotation > 0.);
    assert!(
        scene.profiles[0].drift.heights()[..11]
            .iter()
            .all(|&h| h == 0.)
    );
    assert!(!scene.mold(&world, None));
    assert!(scene.mold(&world, Some([73., grown.y])));
    assert!(scene.mold(&world, Some([13., 49.])));
    assert_eq!(scene.balls.len(), 1);
    assert_eq!(scene.balls[0].sprite.radii, grown.radii);
}
