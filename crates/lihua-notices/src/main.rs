//! What iOS runs when a server has called this iPhone, without Lihua. The call says no more than that there is something, so
//! this asks the server what it is, and has iOS show that.

#![cfg_attr(target_os = "ios", no_main)]

#[cfg(target_os = "ios")]
mod extension;

#[cfg(not(target_os = "ios"))]
fn main() {}
