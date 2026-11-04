//! `honk0` bootstrap compiler library.

pub mod ast;
pub mod diag;
pub mod frontmatter;
pub mod lexer;
pub mod loader;
pub mod parser;
pub mod resolve;
pub mod runner;
pub mod token;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
