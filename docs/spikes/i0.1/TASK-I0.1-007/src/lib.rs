//! Library surface of `worktree-spike` (TASK-I0.1-007). The thin binary in
//! `main.rs` only parses argv; all probe logic lives here so integration
//! tests can drive the same code paths the Harness operations run.

pub mod gitx;
pub mod guard;
pub mod host;
pub mod util;
pub mod verify;
pub mod worktree;
