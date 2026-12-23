use seasons_core::Drift;

#[test]
fn deposits_only_on_the_half_open_edge_and_caps_height() {
    let mut drift = Drift::new(20);
    drift.set_edge(0..20, 10);
    for outside in [-0.1, 20.0, f32::NAN] {
        assert!(!drift.deposit(outside));
    }
    assert!(drift.deposit(0.0));
    assert!((0.0..14.0).contains(&drift.heights()[0]) && drift.heights()[0] > 0.0);
    for _ in 0..100 {
        assert!(drift.deposit(0.0));
    }
    assert_eq!(drift.heights(), &[14.0, 0.0, 0.0, 0.0]);
}

#[test]
fn smoothing_spreads_snow_to_neighbours_without_losing_height() {
    for x in [0.0, 6.0] {
        let mut drift = Drift::new(18);
        drift.set_edge(0..18, 10);
        assert!(drift.deposit(x));
        let before: f32 = drift.heights().iter().sum();
        drift.smooth(0.05);
        let after = drift.heights();
        assert!(after[1] > 0.0 && after[1] < before);
        assert!((after.iter().sum::<f32>() - before).abs() < 0.0001);
        if x == 6.0 {
            assert_eq!(after[0], after[2]);
            assert!(after[0] > 0.0);
        }
    }
}
