// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

// FIXME: Should we move to layouts subdir?

use crate::{
    impl_widget_any,
    widget::{MeasureCtx, Widget},
    Size, SizePolicy, SizePolicy2D,
};

/// An invisible gap: of a fixed size, or taking the free space of a row
/// ([`horizontal_stretch`](Self::horizontal_stretch)) or a column
/// ([`vertical_stretch`](Self::vertical_stretch)).
#[derive(Clone, Copy, Debug, Default)]
pub struct Spacer {
    size: Size,
    policy: Option<SizePolicy2D>,
}

impl Spacer {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            size: Size::new(width, height),
            policy: None,
        }
    }

    /// Takes the free width of a row: what follows goes to its right end.
    pub fn horizontal_stretch() -> Self {
        Self {
            size: Size::ZERO,
            policy: Some(SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Fixed)),
        }
    }

    /// Takes the free height of a column.
    pub fn vertical_stretch() -> Self {
        Self {
            size: Size::ZERO,
            policy: Some(SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Expanding)),
        }
    }

    pub fn vertical(height: f32) -> Self {
        Self::new(0.0, height)
    }

    pub fn horizontal(width: f32) -> Self {
        Self::new(width, 0.0)
    }

    pub fn size(&self) -> Size {
        self.size
    }
}

impl Widget for Spacer {
    fn size_policy(&self) -> SizePolicy2D {
        self.policy
            .unwrap_or(SizePolicy2D::new(SizePolicy::Fixed, SizePolicy::Fixed))
    }

    fn measure(&mut self, _ctx: &mut MeasureCtx, _available: Size) -> Size {
        self.size
    }

    impl_widget_any!();
}
