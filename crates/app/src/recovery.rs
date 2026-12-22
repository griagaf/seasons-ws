pub fn draw<T, E>(
    renderer: &mut Option<T>,
    create: impl FnOnce() -> Result<T, E>,
    draw: impl FnOnce(&mut T) -> Result<(), E>,
) -> Result<(), E> {
    let result = match renderer {
        Some(ready) => draw(ready),
        None => create().and_then(|mut ready| {
            draw(&mut ready)?;
            *renderer = Some(ready);
            Ok(())
        }),
    };
    if result.is_err() {
        *renderer = None;
    }
    result
}

#[cfg(test)]
mod tests;
