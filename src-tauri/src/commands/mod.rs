//! The commands the window can call, by area. The window never runs git itself: each one is a thin
//! wrapper over a function of `nurgit_git` (or of the other crates).

pub mod analysis;
pub mod files;
pub mod history;
pub mod merge;
pub mod network;
pub mod refs;
pub mod repository;
pub mod submodules;

#[cfg(test)]
mod wiring_tests;
