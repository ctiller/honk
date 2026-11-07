use crate::ast::{TypeExpr, TypeKind};
use crate::token::ArrayKind;

pub const BF_MEMBER: u32 = 1 << 0;
pub const BF_PROPERTY: u32 = 1 << 1;
pub const BF_TYARGS: u32 = 1 << 2;
pub const BF_WRITE: u32 = 1 << 3;
pub const BF_REUSABLE: u32 = 1 << 4;
pub const BF_SHRINKS: u32 = 1 << 5;
pub const BF_SLICEPOOL: u32 = 1 << 6;
pub const BF_OUTARG: u32 = 1 << 7;

pub const BR_FIXED: u32 = 1 << 0;
pub const BR_VAR: u32 = 1 << 1;
pub const BR_LIMITED: u32 = 1 << 2;
pub const BR_GROW: u32 = 1 << 3;
pub const BR_GROWSHRINK: u32 = 1 << 4;
pub const BR_SLICE: u32 = 1 << 5;
pub const BR_ANY: u32 = BR_FIXED | BR_VAR | BR_LIMITED | BR_GROW | BR_GROWSHRINK | BR_SLICE;
pub const BR_GROWABLE: u32 = BR_LIMITED | BR_GROW | BR_GROWSHRINK;
pub const BR_INDEXABLE: u32 = BR_FIXED | BR_LIMITED | BR_GROW | BR_GROWSHRINK;
pub const BR_SHRINKABLE: u32 = BR_LIMITED | BR_GROWSHRINK | BR_GROW;

pub fn recv_kind_of(t: &TypeExpr) -> u32 {
    match &t.kind {
        TypeKind::Slice { .. } => BR_SLICE,
        TypeKind::Array { akind, .. } => match akind {
            ArrayKind::Fixed => BR_FIXED,
            ArrayKind::Var => BR_VAR,
            ArrayKind::Limited => BR_LIMITED,
            ArrayKind::Grow => BR_GROW,
            ArrayKind::GrowShrink => BR_GROWSHRINK,
        },
        _ => 0,
    }
}

#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinKind {
    Print,
    Str,
    Format,
    Assert,
    Abort,
    NativeStackOverflowAbort,
    Exit,
    HardwareThreads,
    ThreadSpawn,
    ThreadSpawnContained,
    ThreadWait,
    QPut,
    QGet,
    QPoll,
    QLimit,
    Default,
    Copy,
    MoveFrom,
    ToBytes,
    BytesOf,
    FromBytes,
    EmbedFile,
    Len,
    Cap,
    IndexOf,
    RangeIndex,
    CheckLength,
    Push,
    Append,
    Pop,
    PopN,
    Resize,
    Clear,
    AllocIndex,
    AllocRef,
    Free,
    AllocSlice,
    ReallocSlice,
    FreeSlice,
}

#[derive(Debug, Clone, Copy)]
pub struct BuiltinDef {
    pub kind: BuiltinKind,
    pub name: &'static str,
    pub min_args: usize,
    pub max_args: usize,
    pub args: &'static str,
    pub rets: &'static str,
    pub recv: u32,
    pub grows: &'static str,
    pub flags: u32,
}

macro_rules! def {
    ($kind:expr, $name:expr, $min:expr, $max:expr, $args:expr, $rets:expr, $recv:expr, $grows:expr, $flags:expr) => {
        BuiltinDef {
            kind: $kind,
            name: $name,
            min_args: $min,
            max_args: $max,
            args: $args,
            rets: $rets,
            recv: $recv,
            grows: $grows,
            flags: $flags,
        }
    };
}

pub const BUILTIN_DEFS: [BuiltinDef; 39] = [
    def!(BuiltinKind::Print, "print", 0, 99, "", "", 0, "", 0),
    def!(BuiltinKind::Str, "str", 0, 99, "", "", 0, "", 0),
    def!(
        BuiltinKind::Format,
        "format",
        1,
        99,
        "",
        "",
        BR_GROWABLE,
        "format into",
        BF_MEMBER | BF_WRITE
    ),
    def!(BuiltinKind::Assert, "assert", 1, 1, "", "", 0, "", 0),
    def!(BuiltinKind::Abort, "abort", 1, 1, "", "", 0, "", 0),
    def!(
        BuiltinKind::NativeStackOverflowAbort,
        "native_stack_overflow_abort",
        0,
        0,
        "",
        "",
        0,
        "",
        0
    ),
    def!(BuiltinKind::Exit, "exit", 1, 1, "", "", 0, "", 0),
    def!(
        BuiltinKind::HardwareThreads,
        "hardware_threads",
        0,
        0,
        "",
        "i",
        0,
        "",
        0
    ),
    def!(
        BuiltinKind::ThreadSpawn,
        "thread_spawn",
        1,
        99,
        "",
        "i",
        0,
        "",
        0
    ),
    def!(
        BuiltinKind::ThreadSpawnContained,
        "thread_spawn_contained",
        1,
        99,
        "",
        "i",
        0,
        "",
        0
    ),
    def!(
        BuiltinKind::ThreadWait,
        "thread_wait",
        1,
        2,
        "",
        "",
        0,
        "append to",
        BF_OUTARG
    ),
    def!(BuiltinKind::QPut, "qput", 1, 1, "", "", 0, "", 0),
    def!(BuiltinKind::QGet, "qget", 0, 1, "", "", 0, "", BF_TYARGS),
    def!(BuiltinKind::QPoll, "qpoll", 0, 0, "", "", 0, "", BF_TYARGS),
    def!(
        BuiltinKind::QLimit,
        "qlimit",
        1,
        1,
        "",
        "",
        0,
        "",
        BF_TYARGS
    ),
    def!(
        BuiltinKind::Default,
        "default",
        0,
        0,
        "",
        "",
        0,
        "",
        BF_TYARGS
    ),
    def!(BuiltinKind::Copy, "copy", 1, 1, "", "", 0, "", 0),
    def!(
        BuiltinKind::MoveFrom,
        "move_from",
        2,
        2,
        "",
        "",
        BR_SLICE,
        "",
        BF_MEMBER | BF_WRITE
    ),
    def!(
        BuiltinKind::ToBytes,
        "to_bytes",
        1,
        2,
        "",
        "",
        BR_ANY,
        "append to",
        BF_MEMBER | BF_OUTARG
    ),
    def!(
        BuiltinKind::BytesOf,
        "bytes_of",
        1,
        1,
        "",
        "",
        BR_ANY,
        "",
        BF_MEMBER
    ),
    def!(
        BuiltinKind::FromBytes,
        "from_bytes",
        1,
        1,
        "",
        "",
        0,
        "",
        BF_TYARGS
    ),
    def!(BuiltinKind::EmbedFile, "embed_file", 1, 1, "", "", 0, "", 0),
    def!(
        BuiltinKind::Len,
        "len",
        1,
        1,
        "",
        "i",
        BR_ANY,
        "",
        BF_MEMBER | BF_PROPERTY
    ),
    def!(
        BuiltinKind::Cap,
        "cap",
        1,
        1,
        "",
        "i",
        BR_LIMITED,
        "",
        BF_MEMBER | BF_PROPERTY
    ),
    def!(
        BuiltinKind::IndexOf,
        "index_of",
        2,
        2,
        "",
        "i",
        BR_INDEXABLE,
        "",
        BF_MEMBER
    ),
    def!(
        BuiltinKind::RangeIndex,
        "range_index",
        2,
        3,
        "",
        "i",
        BR_INDEXABLE,
        "",
        BF_MEMBER
    ),
    def!(
        BuiltinKind::CheckLength,
        "check_length",
        2,
        3,
        "i",
        "i",
        BR_GROW | BR_GROWSHRINK,
        "",
        BF_MEMBER
    ),
    def!(
        BuiltinKind::Push,
        "push",
        2,
        2,
        "e",
        "r",
        BR_GROWABLE,
        "push into",
        BF_MEMBER | BF_WRITE
    ),
    def!(
        BuiltinKind::Append,
        "append",
        2,
        2,
        "a",
        "",
        BR_GROWABLE,
        "append to",
        BF_MEMBER | BF_WRITE
    ),
    def!(
        BuiltinKind::Pop,
        "pop",
        1,
        1,
        "",
        "e",
        BR_SHRINKABLE,
        "",
        BF_MEMBER | BF_WRITE | BF_SHRINKS
    ),
    def!(
        BuiltinKind::PopN,
        "pop_n",
        2,
        2,
        "i",
        "",
        BR_SHRINKABLE,
        "",
        BF_MEMBER | BF_WRITE | BF_SHRINKS
    ),
    def!(
        BuiltinKind::Resize,
        "resize",
        2,
        3,
        "",
        "",
        BR_SHRINKABLE,
        "resize",
        BF_MEMBER | BF_WRITE | BF_SHRINKS
    ),
    def!(
        BuiltinKind::Clear,
        "clear",
        1,
        1,
        "",
        "",
        BR_SHRINKABLE,
        "",
        BF_MEMBER | BF_WRITE | BF_SHRINKS
    ),
    def!(
        BuiltinKind::AllocIndex,
        "alloc_index",
        2,
        2,
        "e",
        "i",
        BR_GROW,
        "allocate in",
        BF_MEMBER | BF_WRITE | BF_REUSABLE
    ),
    def!(
        BuiltinKind::AllocRef,
        "alloc_ref",
        2,
        2,
        "e",
        "r",
        BR_GROW,
        "allocate in",
        BF_MEMBER | BF_WRITE | BF_REUSABLE
    ),
    def!(
        BuiltinKind::Free,
        "free",
        2,
        2,
        "i",
        "",
        BR_GROW,
        "",
        BF_MEMBER | BF_WRITE | BF_REUSABLE
    ),
    def!(
        BuiltinKind::AllocSlice,
        "alloc_slice",
        2,
        2,
        "",
        "s",
        BR_GROW,
        "allocate in",
        BF_MEMBER | BF_WRITE | BF_SLICEPOOL
    ),
    def!(
        BuiltinKind::ReallocSlice,
        "realloc_slice",
        3,
        3,
        "",
        "s",
        BR_GROW,
        "allocate in",
        BF_MEMBER | BF_WRITE | BF_SLICEPOOL
    ),
    def!(
        BuiltinKind::FreeSlice,
        "free_slice",
        2,
        2,
        "",
        "",
        BR_GROW,
        "",
        BF_MEMBER | BF_WRITE | BF_SLICEPOOL
    ),
];

pub fn lookup_builtin(name: &str) -> Option<&'static BuiltinDef> {
    BUILTIN_DEFS.iter().find(|d| d.name == name)
}

pub fn builtin_of(kind: BuiltinKind) -> &'static BuiltinDef {
    &BUILTIN_DEFS[kind as usize]
}

pub fn builtin_by_kind(kind: i32) -> &'static BuiltinDef {
    let idx = usize::try_from(kind).expect("builtin kind out of bounds");
    let def = BUILTIN_DEFS.get(idx).expect("builtin kind out of bounds");
    assert_eq!(def.kind as usize, idx);
    def
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag::Line;

    #[test]
    fn test_builtins_table() {
        assert_eq!(BUILTIN_DEFS.len(), 39);
        for (i, def) in BUILTIN_DEFS.iter().enumerate() {
            assert_eq!(def.kind as usize, i);
            assert_eq!(builtin_of(def.kind).name, def.name);
            assert_eq!(builtin_by_kind(i as i32).name, def.name);
            assert_eq!(lookup_builtin(def.name).unwrap().kind, def.kind);
        }
    }

    #[test]
    fn test_recv_kind() {
        let dummy = Line::default();
        let s = TypeExpr {
            kind: TypeKind::Slice { sub: 0 },
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: None,
            effects: Vec::new(),
            line: dummy,
            detail_id: 0,
            twin: None,
        };
        assert_eq!(recv_kind_of(&s), BR_SLICE);
        let a = TypeExpr {
            kind: TypeKind::Array {
                akind: ArrayKind::Grow,
                sub: 0,
                size_expr: None,
                len_storage: None,
                size: -1,
            },
            cq: false,
            excl: false,
            alias_use: false,
            tracked: false,
            ix: None,
            effects: Vec::new(),
            line: dummy,
            detail_id: 1,
            twin: None,
        };
        assert_eq!(recv_kind_of(&a), BR_GROW);
    }
}
