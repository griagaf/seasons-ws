use seasons_core::Cursor;

#[test]
fn seam_keeps_both_endpoints_in_physical_pixels() {
    let mut cursor = Cursor::default();
    let dt = 1.0 / 60.0;
    assert_eq!(cursor.sample(Some([-40, 100]), dt), None);
    let path = cursor.sample(Some([60, 120]), dt).expect("crossing");
    let left = path.relative_to([-2560, -360]);
    let right = path.relative_to([0, 0]);
    assert_eq!(left.from, [2520.0, 460.0]);
    assert_eq!(left.to, [2620.0, 480.0]);
    assert_eq!(right.from, [-40.0, 100.0]);
    assert_eq!(right.to, [60.0, 120.0]);
}

#[test]
fn gaps_and_missing_positions_break_the_path() {
    let mut cursor = Cursor::default();
    for gap in [0.0, -0.01, f32::NAN, 0.101, 0.25] {
        cursor.sample(Some([1, 2]), 0.02);
        assert_eq!(cursor.sample(Some([500, 60]), gap), None);
        let next = cursor.sample(Some([501, 60]), 0.02).expect("resumed");
        assert_eq!(next.from, [500.0, 60.0]);
        assert_eq!(cursor.sample(Some([501, 60]), 0.02), None);
        assert_eq!(cursor.sample(None, 0.02), None);
        assert_eq!(cursor.sample(Some([90, 90]), 0.02), None);
    }
}
