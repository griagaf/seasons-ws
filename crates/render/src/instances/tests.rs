use super::{MAX_CAPACITY, next_capacity};

#[test]
fn grows_only_when_required() {
    assert_eq!(next_capacity(1000, 0), 1000);
    assert_eq!(next_capacity(1000, 1000), 1000);
    assert_eq!(next_capacity(1000, 1001), 2000);
    assert_eq!(next_capacity(1000, 6000), 6000);
}

#[test]
fn bounds_geometric_growth_without_truncating_the_request() {
    assert_eq!(next_capacity(MAX_CAPACITY - 1, MAX_CAPACITY), MAX_CAPACITY);
    assert_eq!(
        next_capacity(MAX_CAPACITY, MAX_CAPACITY + 1),
        MAX_CAPACITY + 1
    );
}
