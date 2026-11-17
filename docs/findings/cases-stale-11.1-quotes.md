# Cases quote §11.1 text since reworded

`tests/typing/let_initializer_scope.honk:13-16` ("In a block, a `let` …",
"calls the function `depth`"), `tests/syntax/global_function_names.honk:25`
and `tests/errors_tc/prelude_name_hidden_call.honk:13` ("a call looks up
its name as any use does"), `tests/coverage/syn_const_sub_overflow.honk:10`
("Global initializers are evaluated at compile time") and
`tests/syntax/declaration_qualifier_not_looked_up.honk` ("a namespace path
from the global one") quote §11.1 sentences it no longer has. Fix: quote
the current text.
