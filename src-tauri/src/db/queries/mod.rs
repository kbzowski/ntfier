//! Database query implementations.
//!
//! Organized by entity type for maintainability.

mod ignore_rules;
mod notifications;
mod servers;
mod settings;
mod subscriptions;

// Re-export query implementations via Database impl blocks
#[cfg(test)]
pub use notifications::tests::{db_with_sub, notification};
