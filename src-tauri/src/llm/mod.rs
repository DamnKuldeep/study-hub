//! Everything about the AI: the two providers, talking to a model, the agent that gathers what an answer needs,
//! and writing the answer.

pub mod agent;
pub mod ask;
pub mod client;
pub mod code;
pub mod evidence;
pub mod expand;
pub mod json;
pub mod prep;
pub mod prompt;
pub mod provider;
pub mod rerank;
pub mod quota;
pub mod vision;
pub mod visuals;
pub mod web;
