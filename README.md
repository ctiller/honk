# Honk

**Prove what matters. Check the rest.**

An experimental systems language for code and its claims.

> **Agentically developed. Very much a work in progress.**
>
> Honk is an exploratory project developed with AI agents. We make no claims of
> soundness, correctness, or even that it works at all. Design descriptions,
> proof terminology, and reported test results are not guarantees.

<img src="web/art/mascot.png" width="320" alt="Honk’s spotted guineafowl mascot squeezing a brass horn">

[Homepage](https://honk-lang.info/) ·
[Explore Honk](https://honk-lang.info/tour) ·
[Specification](https://honk-lang.info/spec) ·
[Status](https://honk-lang.info/status) ·
[The slides (PDF)](web/site/honk.pdf)

## Code and its claims, in one language

Honk brings specifications, proofs, capabilities, and executable code into the
same type system. Proof-only work erases; the program is what runs.

The project is under active development. The [tour](https://honk-lang.info/tour)
explains the ideas; the [specification](https://honk-lang.info/spec) defines them.
[Compiler support continues to evolve.](https://honk-lang.info/status)

Honk draws primarily from **Goose, Effekt, Verus, and Lean**.

* **Demands define the claim.** State what must hold separately from how it is
  implemented. Contracts follow the declaration; evidence must meet its requirements.
* **Effects bring I/O into reach.** Lexical capabilities describe what code may do.
  Handlers let the same code use real sockets or a controlled stream in a test.
* **Evidence can grow stronger.** Make assumptions, runtime checks, fuzzing, and
  proofs visible. Raise the required evidence when a claim matters.

### A demand from this web server

```honk
proof request_roundtrip_holds(route: i64, head: bool)
    requires route >= 1 && route <= 9;
    request_roundtrip(route, head);
```

Render a request, parse it again, and recover its route and method.
[See the implementation and evidence.](https://honk-lang.info/tour#demands)
The declaration lives in [the HTTP demand module](web/server/http_demand.honk).

## Repository

* [Design and specification](docs/design/README.md)
* [Open findings](docs/findings/)
* [Repository rules](docs/rules/README.md)
* [Falsification review policy](docs/rules/review.md)
* [Test ladder and acceptance criteria](docs/rules/testing.md)
* [Compiler architecture status](docs/status/architecture-and-direction.md)
* [What is verified](verify/ARCHITECTURE.md) and [the roadmap to a verified compiler](verify/ROADMAP.md)
* [Bootstrap compiler (`honk0`)](crates/honk0/src/main.rs)
* [Lean kernel checker (`lean-kernel`)](crates/lean-kernel/src/lib.rs)
* [Self-hosted compiler (`honkc`)](honkc/README.md)
* [Formatter (`honkfmt`)](honkfmt/README.md)
* [Honk to Lean (`honkic`)](honkic/README.md)
* [Proved over the code (`verify/proved`)](verify/proved/README.md)
* [Standard and proof library (`stdlib`)](stdlib/README.md)
* [Library ports (`ports`)](ports/README.md)
* [Hypervisor OS in Honk: design proposal (`os`)](os/DESIGN.md)
* [Website and Honk TLS server (`web`)](web/README.md)
* [Language acceptance cases (`tests`)](tests/README.md)
