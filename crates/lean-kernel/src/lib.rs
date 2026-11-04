//! Reference Lean 4 kernel checker types and verification entry points.

/// Universe level in the Lean kernel (`Zero`, `Succ`, `Max`, `IMax`, `Param`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Level {
    Zero,
    Succ(u32),
    Max(u32, u32),
    IMax(u32, u32),
    Param(u32),
}
