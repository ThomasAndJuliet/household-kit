//! The renderer of the kit's own tests, unwrapped.
//!
//! [`test_fonts::renderer`](crate::test_fonts::renderer) answers an
//! `Option`, because an application has it as `spec::renderer` and library
//! code has no panic path. A test has nothing to do without a renderer, so
//! the kit's tests take it from here, where the absence is the test's
//! failure, said once.
//!
//! It is a module of its own and not a function of `test_fonts`, because
//! the integration tests include that file as their own module (see its
//! head), and a function there that they do not call would be dead code in
//! each of them.

/// The headless tiny-skia renderer at the default font and 14 px, with the
/// test fonts pinned: `test_fonts::renderer`, or the test fails here.
pub(crate) fn renderer() -> cosmic::Renderer {
    crate::test_fonts::renderer().expect("a headless tiny-skia renderer")
}
