//! The AI's knowledge base: documents cut into passages, searchable by keyword and by meaning.

pub mod chunk;
pub mod retrieve;
pub mod store;

pub use retrieve::{Passage, Query, Scope, ScopeInfo};
