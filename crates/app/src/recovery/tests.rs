use super::Device as Recovery;

#[test]
fn discards_failed_renderer_then_recovers_after_a_failed_rebuild() {
    struct Device<'a>(&'a std::cell::Cell<u32>);
    impl Drop for Device<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    let drops = std::cell::Cell::new(0);
    let mut device = Recovery(Some(Device(&drops)));
    let lost = device.draw(|| Ok(Device(&drops)), |_| Err("lost"));
    assert_eq!(lost, Err("lost"));
    assert!(device.0.is_none());
    assert_eq!(drops.get(), 1);

    let retry = device.draw(|| Err("lost"), |_| Ok(()));
    assert_eq!(retry, Err("lost"));
    assert!(device.0.is_none());

    device
        .draw(|| Ok(Device(&drops)), |_| Ok::<_, &str>(()))
        .expect("replacement should render");
    assert!(device.0.is_some());
    assert_eq!(drops.get(), 1);
}

#[test]
fn discards_a_new_renderer_if_its_first_frame_fails() {
    let mut device = Recovery::empty();
    let first = device.draw(|| Ok(()), |()| Err("lost"));
    assert_eq!(first, Err("lost"));
    assert!(device.0.is_none());
}
