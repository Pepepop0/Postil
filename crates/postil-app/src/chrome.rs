//! Window chrome: the client-side top row and the resize edges of the undecorated window.

mod edges;
mod topbar;
mod window_actions;

pub use edges::{EDGE_SIZE, edge_zones};
pub use topbar::{Topbar, TopbarEvent};
pub use window_actions::{SystemWindow, WindowActions};
