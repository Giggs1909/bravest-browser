//! Bravest's platform-independent half: settings, theme tokens, and the
//! Shields engine.
//!
//! Every Bravest shell - the tao/wry desktop window, the Android WebView app,
//! the SwiftUI iOS app - runs this crate. The shells only own what is
//! genuinely platform-shaped (a window, a webview, a toolbar); the rules that
//! decide what a browser *is* live here once.

// These modules were written before the crate split and carry cosmetic lints
// (collapsed-if, type aliases, counter loops). Correctness lints stay on.
#![allow(
    clippy::collapsible_if,
    clippy::explicit_counter_loop,
    clippy::field_reassign_with_default,
    clippy::type_complexity
)]

pub mod bangs;
pub mod config;
pub mod ffi;
pub mod net;
pub mod shields;
