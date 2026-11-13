# honki runs on past a hole

Targets §5.1 and §5.2 end honki's run at a hole, an `assert` found false
that `runtime_check()` does not check, but honki continues: a program
asserting `x > 5 by { sorry(..) }` with `x = 1` prints the line after it,
and `honki call` reports `outcome normal` (`honki/run/stmt.honk:158-163`
still carries a PENDING marker). Fix: honki stops there.
