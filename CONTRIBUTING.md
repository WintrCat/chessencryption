# Contributing

Thanks for considering a contribution. This project has one rule that outranks
everything else:

> **Shachofen must never lose a byte, must never break v0 compatibility, and
> must never claim a security guarantee it does not provide.**

That rule decides most review outcomes before any style question comes up.

---

## 1. Before you write code

For anything larger than a typo:

1. Open an issue (bug report, format proposal, or design question).
2. Read [`docs/format-v0.md`](docs/format-v0.md) (the compatibility contract),
   the relevant part of [`docs/roadmap.md`](docs/roadmap.md), and, for anything
   on the path to `1.0.0`, the release gate in
   [`docs/v1-criteria.md`](docs/v1-criteria.md).
3. For a format or bitstream change, wait for agreement on the contract first.
   Code written before the contract is usually thrown away, because the
   contract is what reviewers check against.
4. For anything touching cryptography, key handling, or format v2, read
   [`SECURITY.md`](SECURITY.md) and expect a security review.

No format, cipher suite, or security property may be advertised anywhere
(README, release notes, `--help`) before its specification, test vectors and
tests exist.

---

## 2. Development setup

### Rust workspace

```sh
# Rust 1.88 or newer
rustup toolchain install 1.88
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Optional tooling:

```sh
cargo +stable install cargo-deny cargo-audit --locked
cargo +nightly install cargo-fuzz --locked
cargo deny check
cargo audit
```

### Python oracle (available now)

The frozen Python implementation in [`legacy/`](legacy) is the reference
encoder/decoder for v0. Use **python-chess 2.0.0**, the version the fixtures
were generated with:

```sh
python3 -m venv .venv
.venv/bin/pip install 'chess==2.0.0'
cd legacy
../.venv/bin/python cli.py encode test/test.txt /tmp/out.pgn
../.venv/bin/python cli.py decode /tmp/out.pgn /tmp/recovered.bin
```

Do not change the Python codec to make a Rust test pass. If the two disagree,
the Rust code is wrong until proven otherwise; if the Python code itself has a
bug, document it in `docs/format-v0.md` and add a fixture before changing
anything.

### Fuzzing

```sh
cargo install cargo-fuzz --locked
cd fuzz && cargo +nightly fuzz run decode
```

Fuzz targets must never panic on untrusted input; they may only return errors.

The build must work offline (`cargo build --offline`) and must not require a C
compiler for the default feature set.

---

## 3. What a pull request must contain

| Change | Required in the same pull request |
| --- | --- |
| Bug fix | a regression test that fails before the fix |
| Bitstream / format change | updated `docs/format-v0.md` (or the v2 spec), fixtures, differential tests, and C1–C6 evidence |
| Game-splitting or rules change | parity tests against the Python oracle for every affected terminal condition |
| New CLI flag | docs update, parser tests, integration test |
| New dependency | justification, licence check, `cargo deny` result, measured binary-size delta |
| Cryptographic change | security review, known-answer tests, test vectors, no hand-written primitives |
| Behaviour change | `README.md` / `docs/` update and an entry in [`CHANGELOG.md`](CHANGELOG.md) |
| Anything touching output writing | tests for every affected failure mode: truncation, overwrite, partial write, Windows rename |

Additionally:

- `cargo fmt` and `cargo clippy -D warnings` must be clean;
- CI must be green on Linux, macOS and Windows;
- the binary-size gate must pass, or the growth must be justified in the
  description;
- no new `unsafe` in our crates (the core forbids it);
- no dependency added "to save lines of code";
- memory must stay bounded: no full-file buffering in the codec.

---

## 4. Compatibility rules

The v0 contract is defined in [`docs/format-v0.md`](docs/format-v0.md). The
short version:

- **C1** `rust_decode(rust_encode(x)) == x`
- **C2** `python_decode(rust_encode(x)) == x`
- **C3** `rust_decode(python_encode(x)) == x`
- **C4** Rust and Python encoders produce the same game count and identical
  move sequences per game.
- **C5** Malformed input fails with a non-zero exit code and no partial output;
  no panics.
- **C6** Empty and very large inputs behave correctly.

PGN text is **not** part of the contract. Different writers may emit different
headers, move numbers and SAN formatting. Never compare PGN text byte-for-byte;
compare game count and move sequences.

The following v0 quirks are intentional and must be preserved:

- a zero-width move plays nothing (empty input becomes an empty game);
- the last move of the last game is truncated to the byte remainder;
- moves are sorted by UCI string, not by library order.

If you believe a quirk should change, propose a v2 format. Do not silently
change v0.

---

## 5. Code style

- Idiomatic Rust, `rustfmt` defaults, edition 2021.
- Prefer plain functions and small enums over trait objects, generics and
  abstraction layers. If a new module needs a diagram to explain, it is
  probably too complex for this project.
- Errors are one `enum Error` with a `Display` implementation. `thiserror` is
  acceptable for boilerplate; no error-chain frameworks.
- No panics on input data. `unwrap`/`expect` are acceptable only for invariants
  that cannot fail, and must be commented as such.
- No `unsafe` in our crates. Ever. If a dependency needs it, that is a
  discussion, not a decision.
- Comments explain *why* (especially in the bitstream and container writers);
  the code explains *what*.
- Keep the hot paths obvious: a reader should be able to verify the
  "consume bits, play the indexed move, emit PGN" loop by reading it top to
  bottom.
- Streaming is a hard requirement: the encoder must not read the whole input,
  and the decoder must not hold all games in memory.

---

## 6. Testing expectations

Every behavioural change needs a test. Specifically:

- contract clauses map to named tests (`c1_roundtrip`, `c2_python_decode`,
  `c3_rust_decode_python_encode`, `c4_move_sequences`, …);
- corrupted and refusal cases are as important as success cases;
- tests must not touch the network, must not depend on the clock, and must
  clean up their temporary directories;
- small fixtures are committed with a SHA-256 manifest; large samples are
  generated from `legacy/test/` by the oracle script and are not committed;
- every fixture records the python-chess version used to generate it;
- fuzzing is expected for the decoder, the PGN parser and (in v2) the header,
  chunk reassembler, range decoder and ECC recovery.

If Rust produces a PGN that the Python decoder cannot decode, **that is the
highest-priority bug class in the project**. Include the input bytes, the PGN,
the Python and Rust versions, and the exact command.

---

## 7. Reporting bugs

Use the issue templates for non-security bugs. For a suspected vulnerability,
follow [`SECURITY.md`](SECURITY.md) and do not disclose the details in a public
issue.

For a suspected data-corruption or compatibility bug:

1. Stop using the affected version.
2. Keep the original bytes, the PGN, and the decoded output.
3. Do not re-run the command on the same valuable files.
4. Open an issue titled `data corruption: <short description>` or
   `compat: <short description>` with:
   - the exact command and options;
   - the platform, Rust/Python version and python-chess version;
   - the input size and SHA-256;
   - whether the failure is reproducible from a fresh encode.

A valid PGN that decodes to the wrong bytes, or a Rust/Python disagreement on
game boundaries, is treated as critical.

---

## 8. Commit messages

Conventional Commits:

```
feat(core): stream the encoder from a Read
fix(decode): preserve the final truncated chunk
docs: specify the v2 header layout
test(compat): cover castling and promotion ordering
```

Keep the subject under 72 characters. Explain *why* in the body when the change
is not obvious. Do not mix unrelated refactors with a format change.

---

## 9. Licence

By contributing you agree that your contribution is licensed under the MIT
licence of this repository (see [`LICENSE`](LICENSE)). There is no CLA. Do not
copy code from projects with incompatible licences.

Cryptographic code must come from an audited crate with a compatible licence;
do not paste implementations from blog posts or Stack Overflow.

---

## 10. Review culture

Reviews here are about evidence, not preference. Expect questions like:

- Which contract clause does this implement, and which test proves it?
- Does Python still decode this output, and does Rust still decode Python's?
- What happens with a truncated PGN, an empty file, a 4 GiB input, a non-UTF-8
  path, or a Windows rename failure?
- What is the size and memory cost?
- Is this an error, or can it be refused instead of guessed?
- Does this change claim a security property that is not actually provided?

Those questions are not hostility; they are the mechanism by which a format
that hides bytes inside chess games earns trust.
