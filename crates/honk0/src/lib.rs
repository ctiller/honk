//! `honk0` bootstrap compiler library.

pub mod ast;
pub mod baseline;
pub mod bce;
pub mod builtins;
pub mod cli;
pub mod cli_build;
pub mod clone;
pub mod codegen;
pub mod counterpart;
pub mod diag;
pub mod dump;
pub mod erase_proofs;
pub mod exec;
pub mod expansion_bind;
pub mod frontmatter;
pub mod global_eval;
pub mod instances;
pub mod jit;
pub mod lexer;
pub mod loader;
pub mod lower_effects;
pub mod optimize;
pub mod packages;
pub mod parser;
pub mod resolve;
pub mod resolve_alias;
pub mod runner;
pub mod runtime;
pub mod spec_links;
pub mod tcc_exe;
pub mod token;
pub mod tool_cases;
pub mod toolchain;
pub mod type_queries;
pub mod typecheck;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
