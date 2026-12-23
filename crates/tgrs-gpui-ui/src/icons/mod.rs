//! The icons for `svg().path(...)`, which draws them in the text color.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// Serves the SVGs of `source`.
pub struct Icons {
    /// The SVG at a path like `icons/send.svg`.
    pub source: fn(&str) -> Option<&'static str>,
}

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok((self.source)(path).map(|svg| Cow::Borrowed(svg.as_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
