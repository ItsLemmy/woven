//! Where an element was drawn last, by name, for a test that compares what the user sees side by
//! side, such as a thread's knot and a tab's favicon. GPUI's debug selectors record nothing in a
//! release build, where the tests run, and outside a test this adds nothing to the element.

#[cfg(test)]
thread_local! {
    static DRAWN: std::cell::RefCell<std::collections::HashMap<String, gpui::Bounds<gpui::Pixels>>> =
        std::cell::RefCell::default();
}

/// A child that notes where its parent is drawn under `name`, in a test; none outside one.
pub(super) fn noted(name: impl FnOnce() -> String) -> Option<gpui::Canvas<()>> {
    #[cfg(test)]
    {
        use gpui::Styled as _;
        let name = name();
        Some(
            gpui::canvas(
                |_, _, _| {},
                move |bounds, _, _, _| {
                    DRAWN.with_borrow_mut(|drawn| drawn.insert(name.clone(), bounds));
                },
            )
            .absolute()
            .inset_0(),
        )
    }
    #[cfg(not(test))]
    {
        let _ = name;
        None
    }
}

/// Where the element noted as `name` was drawn last.
#[cfg(test)]
pub(super) fn drawn(name: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    DRAWN.with_borrow(|drawn| drawn.get(name).copied())
}

/// Forgets what was drawn, so a test reads only the frames it draws after.
#[cfg(test)]
pub(super) fn forget() {
    DRAWN.with_borrow_mut(|drawn| drawn.clear());
}
