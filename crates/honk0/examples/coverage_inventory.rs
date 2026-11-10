//! Source inventory before specialization, proof erasure, and optimization.
//! Run from the measured source tree: cargo run --example coverage_inventory.
use honk0::runner::check_files_parse;
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let (_, ast) = check_files_parse(
        &[PathBuf::from("honkc/main.honk")],
        &[PathBuf::from("stdlib")],
    )?;
    if !ast.diagnostics.is_empty() {
        return Err(format!(
            "source inventory has diagnostics: {:?}",
            ast.diagnostics
        ));
    }
    for (path, _) in &ast.sources {
        row(&["file", path])?;
    }
    for f in &ast.functions {
        let kind = if f.is_extern {
            "external"
        } else if f.is_spec || f.is_proof || f.is_property {
            "proof"
        } else if f.body.is_some() {
            "body"
        } else {
            "declaration"
        };
        row(&[
            "function",
            &ast.sources[f.line.file_idx].0,
            &f.line.line.to_string(),
            &f.line.col.to_string(),
            &f.qname,
            kind,
        ])?;
    }
    for h in &ast.handlers {
        for m in &h.members {
            row(&[
                "function",
                &ast.sources[m.line.file_idx].0,
                &m.line.line.to_string(),
                &m.line.col.to_string(),
                &format!("{}::{}", h.qname, m.name),
                "handler",
            ])?;
        }
    }
    Ok(())
}

fn row(fields: &[&str]) -> Result<(), String> {
    if fields.iter().any(|s| s.contains(['\t', '\n', '\r'])) {
        return Err("inventory fields must not contain tabs or newlines".into());
    }
    println!("{}", fields.join("\t"));
    Ok(())
}
