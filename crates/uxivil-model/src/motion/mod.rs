mod anim;
mod bank;
mod chase;
mod curves;
mod switch;

#[cfg(test)]
mod tests;

pub use anim::Anim;
pub use bank::Bank;
pub use chase::{Chase, Scroller, SCROLL_TAU};
pub use curves::*;
pub use switch::{Layer, Switch};
