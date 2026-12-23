use seasons_core::{Drift, Snow};

#[test]
fn crossing_flakes_feed_the_drift_and_respawn_above_the_screen() {
    let mut snow = Snow::new(120, 90);
    let mut falling = Snow::new(120, 90);
    let mut drift = Drift::new(120);
    let edge_y = 45.0;
    drift.set_edge(30..90, edge_y as i32);

    let (mut before, mut after, mut expected) = (Vec::new(), Vec::new(), Vec::new());
    snow.emit(&mut before);
    falling.update(0.05);
    falling.emit(&mut expected);
    snow.update_with_drift(0.05, &mut drift);
    snow.emit(&mut after);

    let mut landed = 0;
    for ((start, falling), actual) in before.iter().zip(&expected).zip(&after) {
        let bottom = start.y + start.radii[1];
        let next_bottom = falling.y + falling.radii[1];
        if bottom < edge_y && next_bottom >= edge_y {
            let fraction = (edge_y - bottom) / (next_bottom - bottom);
            let x = start.x + (falling.x - start.x) * fraction;
            if (30.0..90.0).contains(&x) {
                assert_eq!(actual.y, -actual.radii[1]);
                landed += 1;
                continue;
            }
        }
        assert_eq!(actual, falling);
    }
    assert!(landed > 0);
    assert!(drift.heights().iter().any(|&height| height > 0.0));
}

#[test]
fn full_width_top_edge_collects_visible_snow_without_stopping_fall_below_it() {
    let mut snow = Snow::new(120, 90);
    let mut drift = Drift::new(120);
    drift.set_edge(0..120, 0);
    for _ in 0..400 {
        snow.update_with_drift(0.05, &mut drift);
    }

    let mut sprites = Vec::new();
    drift.emit(&mut sprites);
    assert!(sprites.iter().any(|sprite| sprite.y > 2.0));
    assert!(
        sprites
            .iter()
            .all(|sprite| sprite.y - sprite.radii[1] >= 0.0)
    );
    sprites.clear();
    snow.emit(&mut sprites);
    assert!(sprites.iter().filter(|sprite| sprite.y > 20.0).count() > 500);
}
