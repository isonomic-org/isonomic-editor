// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An element placed in window coordinates once the frame's rows are
//! laid out: a table's grips and bars sit where its rows were drawn in
//! this frame, not the last, so they never trail a scroll.

use ui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Window,
};

/// Where a floating element goes, asked once the rows before it are
/// laid out; `None` draws nothing.
pub(crate) type Place = Box<dyn Fn() -> Option<Bounds<Pixels>>>;

/// A child drawn in the bounds `place` gives, over everything before it.
pub(crate) struct Floating {
    child: Option<AnyElement>,
    place: Place,
}

impl Floating {
    pub fn new(child: AnyElement, place: Place) -> Self {
        Self { child: Some(child), place }
    }
}

impl IntoElement for Floating {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Floating {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (window.request_layout(Default::default(), [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let bounds = (self.place)()?;
        let mut child = self.child.take()?;
        let space = bounds.size.map(AvailableSpace::Definite);
        child.prepaint_as_root(bounds.origin, space, window, cx);
        Some(child)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}
