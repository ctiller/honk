# parse_flt_reference needs "eternal" fuel and has no `timeout`

`tests/stdlib/parse_flt_reference.honk` has no `timeout` key, so
`honki test` runs it with "short" fuel (`honki/driver/suite.honk`,
`fuel_of`: 20,000,000), and it runs out. `docs/rules/testing.md` makes
`timeout` the case's own budget. With `honki run --fuel`:

* 480,000,000 ("long", 24x): out of fuel after the 54 edge cases;
* 2,400,000,000 (120x): matches the oracle;
* 14,400,000,000 ("eternal", 720x): matches the oracle, in 61 s and
  143 MB.

The deleted `cases-fuel-without-timeout` finding listed this case as still
running out under "long"; no timeout was added.

Options: mark the case `timeout: "eternal"`; or shrink its 300,000
generated inputs until "long" covers it.
