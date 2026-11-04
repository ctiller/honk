# 13. Representation and calling convention

This specification defines the low-level representation and ABI for the C
compilation backend.

## 13.1 Data stacks

Each data stack $S$ is controlled by a descriptor `{ top: byte* }`
(`hk_stack_t`). In the main program, descriptors reside in global variables;
in worker threads, an array of descriptors is reached via a hidden thread base
pointer register (§11.2).

Allocation bumps the stack pointer:
```c
p = S.top;
S.top += size;
```
Scope exit restores the stack watermark saved at scope entry. No other runtime
allocation tracking is maintained.

## 13.2 Value layouts

* **Scalars**: little-endian storage of declared width; `bool` is 1 byte
  (`0` or `1`). Unaligned loads and stores are permitted.
* **Fixed structs and arrays**: packed concatenation in declaration order.
  A zero-length array (`T[0]`, `T[..0]`) occupies one unused element slot to
  satisfy C ABI constraints. An empty struct occupies 1 byte. An empty variant
  occupies 1 byte as an independent value, and 0 bytes when stored behind an
  ADT discriminant tag.
* **Variable arrays (`T[]`)**: length field (of declared integer width)
  followed by contiguous elements.
* **Limited arrays (`T[..k]`)**: length field (smallest unsigned integer
  capable of holding $k$) followed by $k$ element slots.
* **Bounded arrays (`T[..]`)**: capacity followed by length (both `u32` by
  default), followed by capacity slots.
* **ADT variants**: zero-based variant index (`u8` for $\le 256$ variants,
  otherwise `u16`). In fixed mode: tag followed by maximum payload storage.
  In variable mode: tag followed by the active variant payload.
* **Varints**: canonical ULEB128 (zigzag encoded when signed, §3.6).
* **References**: single pointer. Fat references to resizable containers carry
  both header pointer and data-stack index. Optionals use `0` as null.
  Self-relative references store signed byte offsets from the field address
  (`0` is null only when declared optional, §3.9). Pool-relative references
  (`in pool`) store `(target - base(pool)) + 1` as an unsigned offset.
* **Slices**: struct `{ data: T*, len: int64 }`.
* **Root structs**: independent field storage with an internal reference
  descriptor. Direct access uses the component's concrete address.
* **Resizable containers**: element buffer resides at the top of the assigned
  data stack. The container header `{ base: byte*, len: int64 }` resides in
  the owning stack frame. `&v` evaluates to the header address. Pushing compiles
  to:
  ```c
  *(T*)S.top = element;
  S.top += sizeof(T);
  header.len++;
  ```
* **Frame objects**: a struct whose tail is a resizable container and whose
  preceding fields are fixed-size is laid out in the native frame as a C struct
  embedding the tail header; only the tail elements reside on the data stack.
  Structs with variable-length prefixes or resizable ADTs reside entirely on
  the data stack.

## 13.3 Calling convention

* **Fixed arguments and returns ($\le 4096$ bytes)**: passed and returned as
  native C values or packed structs. The first scalar/struct return uses the
  platform return register; additional returns use caller-supplied out-pointers.
  Slices and resizable references pass their internal fields as separate C
  parameters. Fixed results containing relative references always return via
  typed out-pointers to construct in place.
* **Larger fixed values ($> 4096$ bytes)**: callers allocate a private copy
  on a scoped data stack and pass a pointer. Return values use caller-supplied
  out-pointers on data stacks.
* **Foreign functions (`extern fn`)**: adhere strictly to the target C ABI
  (§7.10).
* **Nonfixed by-value parameters**: the caller allocates on the parameter's
  assigned data stack (§4.3) and passes the container header by value; the
  callee takes ownership and may grow the container in place.
* **Nonfixed return values**: the destination stack index is fixed by the
  callee's specialization or passed as a hidden argument. The callee emits
  data directly at the destination stack top and returns metadata lengths in
  registers. In element-run append mode (§7.3), only raw elements are emitted,
  ensuring `v.append(f())` produces contiguous elements.
* **Hidden arguments**: passed after declared parameters in this order:
  free-variable references (§7.5), then destination/target stack identities.
  The non-local unwind discriminant (`return from`, §7.9) uses a single
  thread-local integer (`0` for normal execution, $k$ for target frame $k$).

## 13.4 Guard pages and commit order

Data stacks are written front-to-back during in-place construction (§4.2).
On Windows, pages commit on touch via the runtime's vectored exception handler.
On macOS and Linux, the reserved address space is mapped read/write and backed
by kernel zero-fill demand paging. Reused data-stack memory is not re-zeroed,
as uninitialized slots are unreachable by language construction rules (§5.3).
An unmapped guard region after each reservation terminates runaway growth
safely without memory corruption.
