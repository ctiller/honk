# 1. Core concepts

## 1.1 Size classes

Every type belongs to exactly one *size class*:

* **fixed**: byte size is a compile-time constant (after monomorphization).
* **variable**: size is chosen at construction time and never changes afterwards.
* **resizable**: size may change after construction. Two flavors: *grow-only* and *grow-shrink*.
* **root**: an explicitly declared `root struct`, grouping independently stored fields under one owning lifetime. It has no contiguous value layout and may only be owned by a local, a constant global, or an owned (`var`) handler parameter (§3.4).

An ordinary compound type's class is the max over its parts (fixed < variable < resizable), subject to the placement rules in §3.4. Root structs retain their class regardless of their fields; references to them are fixed-size.

Additionally, a type is **flat** if it contains no references, slices, or relative references at any depth and is not a root struct. Only flat values, of types naming no capability instance (§3.11, effects §3.7), may cross thread boundaries (§11.2).

## 1.2 Memory model

A Honk program's memory consists of:

* The **native call stack** (and registers): holds fixed-size locals and temporaries whenever possible, plus variable-size locals via `alloca`-style allocation when profitable.
* **N data stacks**: large virtual-address-space reservations (reserved up front, committed on use). N is computed statically by the compiler (§10.3). Each data stack is a bump pointer. Growth never moves memory; references into a data stack are stable for the life of the data beneath them.
* **Static data**: string literals and constant globals, whose initializers run at compile time. This read-only storage is shared by all program instances (§11.1, §11.2).
* **Atomic globals**: integers and `bool`s changed only by atomic operations, the one writable storage every thread shares (§11.1).

There is no general-purpose heap and no `malloc`. All dynamic allocation is expressed as values living on data stacks, owned by locals, by-value parameters (§7.2), owned (`var`) handler parameters (§3.4, effects §3.7), or a program's storage (§11.3). (The runtime itself may allocate internally for thread queues, §11.2.)

Rewinding a data stack reclaims its storage for subsequent allocations, while normally keeping its pages committed. After a large workload, the runtime may return unused complete pages of a thread program's stacks to the operating system. This preserves all live values and the virtual reservations; subsequent growth remains valid.

## 1.3 The stack invariant

For each data stack:

1. Values are pushed in lifetime order and popped en masse when the owning scope exits. Lifetimes on one stack are strictly nested.
2. At most one *resizable* value is live per stack, and for its entire lifetime it is the topmost value on that stack. The region from a live resizable's first element byte to the stack's current top belongs exclusively to its elements; its own length header lives *below* its elements or outside the stack entirely (§13). Growth is a pointer bump, and no capacity checks are emitted: address space is pre-reserved, and guard pages catch pathological overflow and abort safely.
3. Two simultaneously-live resizable values never share a stack. Locals with disjoint (sequential) lifetimes reuse stacks.
4. A *variable* value may be buried under later allocations on the same stack once its construction completes. While a value is under construction on stack S, nothing else may allocate on S, nor may the resizable value it is being added to shrink (a shrink there conflicts with the borrow of the receiver adding it, §9.6). Nested variable parts are constructed in order, as part of the same construction.
5. Fixed-size values are placed on the native stack / in registers whenever possible; the length header of an outermost resizable local likewise lives in the owning frame, not on the data stack (§13).

The compiler proves all of this statically; there is no runtime bookkeeping beyond the bump pointers themselves.
