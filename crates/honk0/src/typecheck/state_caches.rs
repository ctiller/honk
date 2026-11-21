//! The type checker state's caches and memo tables (state.rs).

use std::collections::{HashMap, HashSet};

use crate::ast::*;

/// Identifiers and callee names mentioned in a node's subtree (including nested `FnDecl` bodies),
/// stored as sorted deduplicated interned string IDs.
#[derive(Debug, Clone, Default)]
pub struct NodeMentions {
    pub idents: Vec<u32>,
    pub callees: Vec<u32>,
}

/// Per-block summary mapping each interned identifier and callee ID in a `Block`
/// node to the `(first_idx, last_idx)` child index in `0..=stmts.len()` (where
/// `stmts.len()` is `tail`), sorted by ID.
#[derive(Debug, Clone, Default)]
pub struct BlockMentions {
    pub idents: Vec<(u32, usize, usize)>,
    pub callees: Vec<(u32, usize, usize)>,
    pub next_exit: Vec<(usize, u8)>,
}

#[derive(Debug, Clone, Default)]
pub struct MentionCache {
    pub sym_to_id: HashMap<String, u32>,
    pub nodes: HashMap<NodeId, NodeMentions>,
    pub blocks: HashMap<NodeId, BlockMentions>,
    pub indexed_localfns: Vec<FnId>,
    pub callers_of: HashMap<u32, Vec<FnId>>,
    pub ident_fns: HashMap<u32, Vec<FnId>>,
    pub reach_by_name: HashMap<u32, Vec<u32>>,
    /// Per nested function, whether its block names it after its declaration.
    pub decl_named: HashMap<FnId, bool>,
    pub used_after_key: (usize, NodeId, Option<NodeId>, usize, usize, u64),
    pub used_after_cache: HashMap<VarDefId, bool>,
}

impl MentionCache {
    pub fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.sym_to_id.get(s) {
            return id;
        }
        let id = self.sym_to_id.len() as u32;
        self.sym_to_id.insert(s.to_string(), id);
        id
    }
}

/// mentions_name summaries keyed by node.
pub type MentionMemo = MentionCache;

/// FxHash (rustc's): for the hot maps of small keys, where SipHash's cost
/// shows. Only for maps whose order nothing reads.
#[derive(Default, Clone, Copy)]
pub struct FxHasher(u64);

impl std::hash::Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(w));
        }
    }
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

pub type FxBuild = std::hash::BuildHasherDefault<FxHasher>;
pub type FxMap<K, V> = HashMap<K, V, FxBuild>;
pub type FxSet<K> = HashSet<K, FxBuild>;

/// `VarDecl` node ids by (file, line), ascending; nodes below `upto` seen.
#[derive(Debug, Default)]
pub struct VarDeclLines {
    pub upto: usize,
    pub at: HashMap<(usize, usize), Vec<NodeId>>,
}
