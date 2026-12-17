//! Server-specific client modules and the unified [`BrokerClient`] trait.
//!
//! Feature gates keep the server clients isolated:
//! - `client-tw` enables the Taiwan (`TwClient`) module.
//! - `client-a` enables the A-share (`AClient`) module.
//! - `client-ft` enables the FT simulated-trading (`FtClient`) module.

pub mod broker;

#[cfg(feature = "client-tw")]
pub mod tw;

#[cfg(feature = "client-a")]
pub mod a;

#[cfg(feature = "client-ft")]
pub mod ft;

#[cfg(feature = "client-tw")]
pub use tw::TwClient;

#[cfg(feature = "client-a")]
pub use a::AClient;

#[cfg(feature = "client-ft")]
pub use ft::FtClient;

pub use broker::BrokerClient;
