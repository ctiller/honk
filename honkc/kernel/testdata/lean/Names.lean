import KFix
open Lean
def main (args : List String) : IO Unit := do
  initSearchPath (← findSysroot)
  let env ← importModules #[{ module := `KFix }] {} 0 (loadExts := false)
  let some idx := env.getModuleIdx? args[0]!.toName | throw (IO.userError "no module")
  for (n, _) in env.constants.map₁.toList do
    if env.getModuleIdxFor? n == some idx && !n.isInternal then
      IO.println n
