//! Browser logic that can run without a window, renderer, network or profile.
//! The desktop host supplies settings and handles I/O.
#![forbid(unsafe_code)]

pub mod address;
pub mod canvas;
pub mod engine;
pub mod geometry;
pub mod library;
pub mod split;
pub mod transfer;
