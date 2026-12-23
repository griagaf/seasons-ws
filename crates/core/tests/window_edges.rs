use seasons_core::{Rect, Window};

fn window(id: usize, [left, top, right, bottom]: [i32; 4]) -> Window {
    Window {
        id,
        bounds: Rect {
            left,
            top,
            right,
            bottom,
        },
    }
}

#[test]
fn front_windows_cut_the_edge_even_when_their_tops_are_offscreen() {
    let source = window(1, [-5, 10, 110, 30]);
    let front = [window(2, [10, -20, 40, 25]), window(3, [25, 4, 45, 11])];
    let mut visible = Vec::new();
    source.exposed_top([100, 60], &front, &mut visible);
    assert_eq!(visible, [0..10, 45..100]);
}

#[test]
fn only_rectangles_intersecting_the_top_row_can_hide_it() {
    let source = window(1, [5, 15, 50, 30]);
    let above = window(2, [0, 0, 60, 15]);
    let below = window(3, [0, 16, 60, 35]);
    let covering = window(4, [0, 15, 60, 35]);
    let mut visible = Vec::new();
    source.exposed_top([100, 60], &[above, below], &mut visible);
    assert_eq!(visible.as_slice(), std::slice::from_ref(&(5..50)));
    source.exposed_top([100, 60], &[covering], &mut visible);
    assert!(visible.is_empty());
}
