//! Device loss handling for a single presentation target.

/// A failed frame invalidates its device even if it was created during that frame.
pub(super) struct Device<T>(Option<T>);

impl<T> Device<T> {
    pub fn empty() -> Self {
        Self(None)
    }
    pub fn draw<E>(
        &mut self,
        create: impl FnOnce() -> Result<T, E>,
        draw: impl FnOnce(&mut T) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut current = match self.0.take() {
            Some(device) => device,
            None => create()?,
        };
        draw(&mut current)?;
        self.0 = Some(current);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
