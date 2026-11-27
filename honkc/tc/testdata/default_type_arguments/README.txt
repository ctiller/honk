Dependent default type arguments (language §7.1)

Run with an already built compiler:
  python3 honkc/tc/testdata/default_type_arguments/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

The direct Cell fixture preserves the acceptance case's declaration and its
explicit earlier argument. Chains cover an earlier explicit, inferred, or
defaulted argument; compound defaults cover a generic nominal wrapper and a
fixed array. Explicit and value-inferred later arguments override a default.
An annotated result still supplies a defaulted argument's type before its
default is used. A caller using the same generic spelling exercises ordinary
substitution without granting an unbound callee parameter that caller binding.

The three negative calls leave an earlier parameter unresolved, use a self
default, or name a later parameter. None may acquire a type accidentally.
Protected acceptance inputs and compiler sources are unchanged by this package.
