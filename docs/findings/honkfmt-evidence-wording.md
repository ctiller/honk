# §7.7 overstates the edited-snippet evidence

`docs/design/07.7-formatting.md` says programs built from snippets, "their
blanks widened at random or bytes edited", must format to what the snippets
do. For edited programs `snippets_near` in `honkfmt/fmt/evidence.honk`
checks only totality, kept tokens and idempotence; only widened programs
are compared with the snippets (`snippets_canonical`). Reword §7.7 to say so.
