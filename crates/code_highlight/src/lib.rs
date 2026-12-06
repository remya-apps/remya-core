//! Shared code theme storage and syntax highlighting for remyad.
pub mod catalog;
pub mod highlight;
pub mod store;
pub mod theme;

pub use highlight::{Highlighter, Request};
pub use store::{MATERIAL, Status, Store, validate_choice};
