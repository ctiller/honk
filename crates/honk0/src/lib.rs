//! `honk0` bootstrap compiler library.

pub mod ast;
pub mod bce;
pub mod builtins;
pub mod clone;
pub mod diag;
pub mod dump;
pub mod erase_proofs;
pub mod expansion_bind;
pub mod frontmatter;
pub mod lexer;
pub mod loader;
pub mod lower_effects;
pub mod optimize;
pub mod parser;
pub mod resolve;
pub mod runner;
pub mod token;
pub mod type_queries;
pub mod typecheck;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
