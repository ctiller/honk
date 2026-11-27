# Discharge diagnostic after a match payload moves

`tests/resources/owned_variant_predicate_reject.honk` expects its failed
discharge at owner construction (14:9). Its `Held h` arm binds by value, even
though the scrutinee is `&owner`. `docs/design/language/08-adts-in-use.md`
states that a linear payload moves into such a binder; borrowing the payload
requires an explicit reference binder and variable-mode payload.

The compiler rejects the false `Receipt` predicate at the moved binder's
scope exit, reported at 15:5. The 2026-11-26 full C run confirms that rejection;
the failure is the oracle's location, not acceptance of an undischarged resource.

The oracle should identify the moved binder's obligation if diagnostics follow
current ownership. If the intended rule is to report original construction
instead, that diagnostic policy needs clarification. Keep the acceptance case
unchanged pending review.
