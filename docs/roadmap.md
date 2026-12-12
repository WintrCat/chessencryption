# Rust rewrite roadmap

> **Status:** v0 codec implemented, release validation in progress · **Owner:** RUdolf1517 · **Last updated:** 2026-12-13
>
> Reference implementation: [`legacy/`](../legacy) (Python 3 + python-chess 2.0.0)
> Format specification: [`format-v0.md`](format-v0.md)
> Current-state audit: [`architecture.md`](architecture.md)

This is the step-by-step plan for replacing the Python implementation with a
Rust implementation that is **bit-for-bit compatible with format v0**, faster,
streaming, and packaged as a single binary.

The plan is written so that every milestone can be merged independently and the
Python implementation stays usable until the Rust one reaches parity.

---

## 1. Why rewrite

| Problem | Current state | Target |
|---------|---------------|--------|
| Encode speed | ≈ 2.7 KiB/s | ≥ 150 KiB/s at parity, ≥ 1 MiB/s optimized |
| Decode speed | ≈ 12 KiB/s | ≥ 2 MiB/s at parity, ≥ 5 MiB/s optimized |
| Memory | O(input + PGN + all games) | O(1) with respect to file size (streaming) |
| Distribution | Python + pip + python-chess | one static binary, no runtime |
| Errors | prints + tracebacks | typed errors + documented exit codes |
| Testing | none | golden + differential + property + fuzz |
| Documentation | one readme | `docs/` with normative format spec |

Non-goals for the Rust port:

- Changing the v0 bit format. v0 must decode forever.
- Adding encryption, compression or error correction to v0.
- A GUI, a web service, or cloud integration.
- A general-purpose chess library. Chess rules are delegated to `shakmaty`.

---

## 2. Non-negotiable compatibility contract

The Rust port is accepted only when all of the following hold for the fixture
corpus and for randomized inputs:

- **C1** `rust_decode(rust_encode(x)) == x`
- **C2** `python_decode(rust_encode(x)) == x`
- **C3** `rust_decode(python_encode(x)) == x`
- **C4** `rust_encode(x)` and `python_encode(x)` have the same game count and
  identical move sequences per game.
- **C5** Malformed input produces a non-zero exit code and a human-readable
  error; no panics, no partial output files.
- **C6** Empty input (0 bytes) and large inputs (≥ 100 MiB) behave correctly.

**PGN text is not part of the contract.** The Rust writer may emit different
headers, move numbers or SAN formatting. Only the move sequence and game
boundaries matter.

Two implementation quirks are part of the contract and must be reproduced:

- **Q1** when the bit width for a ply is 0, no move is played (this is why an
  empty file becomes an empty game);
- **Q2** the decoder's handling of a zero-width move on arbitrary (non-encoder)
  PGN emits one `0` bit. This is unreachable from encoder output, but strict v0
  mode should reproduce it so that decoding arbitrary PGN matches Python.

---

## 3. Target repository layout

```
.
├── Cargo.toml                  # workspace
├── Cargo.lock                  # committed (binary project)
├── rust-toolchain.toml         # pinned stable + components
├── rustfmt.toml
├── clippy.toml
├── README.md
├── LICENSE
├── docs/
│   ├── README.md
│   ├── architecture.md
│   ├── format-v0.md
│   └── roadmap.md
├── crates/
│   ├── shachofen-core/         # no CLI, no global state
│   │   ├── src/lib.rs
│   │   ├── src/bits.rs         # BitReader / BitWriter, MSB-first
│   │   ├── src/format.rs       # v0 constants + chunk-width math
│   │   ├── src/encode.rs       # Encoder
│   │   ├── src/decode.rs       # Decoder
│   │   ├── src/rules.rs        # Rules trait + shakmaty adapter
│   │   ├── src/pgn.rs          # PGN read/write adapter
│   │   └── src/error.rs
│   └── shachofen-cli/
│       └── src/main.rs         # clap front-end
├── tests/                      # workspace integration tests
│   └── fixtures/               # small golden files (checked in)
├── tools/
│   └── oracle.py               # Python oracle: generate fixtures, differential runs
└── legacy/                     # frozen Python implementation
```

Rationale:

- **`shachofen-core`** is pure and testable without files or a terminal. It
  exposes streaming functions over `Read`/`Write`.
- **`shachofen-cli`** owns argument parsing, progress, exit codes and atomic
  file replacement.
- **`tools/oracle.py`** imports the frozen `legacy/` modules and is the source
  of truth for compatibility. It is dev-only and never shipped.
- **`legacy/`** is kept as the reference implementation for at least one major
  release, and as the oracle for differential testing.

---

## 4. Public API design (core)

```rust
pub struct EncodeOptions {
    /// Reproduce v0 exactly (default). Reserved for future formats.
    pub format: Format,
    /// Optional progress callback, called once per completed game.
    pub progress: Option<Box<dyn FnMut(&Progress)>>,
}

pub struct DecodeOptions {
    pub format: Format,
    /// v0 strict mode: reproduce Python decoder quirks on arbitrary PGN.
    pub strict_v0: bool,
}

pub struct EncodeStats { pub games: u64, pub moves: u64, pub bytes_in: u64, pub bytes_out: u64 }
pub struct DecodeStats { pub games: u64, pub moves: u64, pub bytes_out: u64 }

pub fn encode<R: Read, W: Write>(
    input: R,
    output: W,
    opts: &EncodeOptions,
) -> Result<EncodeStats, Error>;

pub fn decode<R: Read, W: Write>(
    input: R,
    output: W,
    opts: &DecodeOptions,
) -> Result<DecodeStats, Error>;
```

Design rules:

- No printing inside the core. The CLI writes to stderr.
- No `unwrap`/`expect` on user input. Every failure becomes `Error`.
- Errors are typed (`thiserror`) and map to documented exit codes.
- The core is `#![forbid(unsafe_code)]` unless a benchmark proves it necessary.
- The writer must be buffered by the caller or internally (`BufWriter`).

---

## 5. Chess rules adapter

All chess logic goes through one small trait so it can be differentially tested
and, if needed, swapped:

```rust
pub trait Rules: Sized {
    fn start() -> Self;
    fn legal_moves_sorted(&self, out: &mut MoveList); // ascending UCI
    fn push_uci(&mut self, uci: &str) -> Result<(), Error>;
    fn is_terminal(&self) -> bool; // legal<=1 || insufficient || claimable draw
    fn history_pgn(&self) -> String;
}
```

Implementation notes:

- Use `shakmaty` for position, legal moves, UCI formatting, insufficient
  material, fifty-move rule and repetition detection.
- **Sort by UCI string ourselves.** Never rely on the library's move order.
  For speed, encode the sort key as `(from_square, to_square, promotion_rank)`
  because square indices are already `a1..h8` and promotion ASCII order is
  `b < n < q < r`; verify the key against a string sort in tests.
- `Move::Castle` must be serialized as king-from → king-to (`e1g1`, `e1c1`,
  `e8g8`, `e8c8`) to match python-chess.
- Repetition detection needs history. Use `shakmaty::PositionHistory` (or an
  equivalent zobrist-hash ring buffer) and verify threefold semantics against
  python-chess.
- **Do not trust** `is_insufficient_material` to be identical between libraries.
  python-chess uses a specific, non-obvious predicate (for example K+N vs K+N
  is **not** considered insufficient because the opponent's knight enables a
  selfmate). Port the predicate from `legacy/.venv/.../chess/__init__.py`
  (`Board.has_insufficient_material`) and property-test it against
  python-chess over random positions.
- Add a debug assertion that `legal_moves ≤ 218` and therefore `k ≤ 7`.

---

## 6. Streaming design

### 6.1 Encoder

The encoder never needs the file length up front:

1. Fill a small bit buffer from the input reader (e.g. 8 KiB chunks).
2. `k = min(floor(log2(L)), buffered_bits_remaining)`.
3. If the buffer is low and the reader is not at EOF, refill.
4. If EOF and `buffered_bits_remaining < k`, truncate `k` to the remaining
   bits; this is the final chunk.
5. Emit a PGN game whenever the terminal predicate fires or the payload ends.
6. Handle the zero-length input case by emitting one empty game, matching Q1.

Memory: one input chunk, one move list, one PGN game buffer, one output buffer.
No dependence on file size.

### 6.2 Decoder

The tricky part is that the **last move of the last game** is the only move with
a truncated width, and the decoder does not know a game is last until EOF.

Solution: stream game by game and **hold back the final move of each game**:

1. Parse one game.
2. Replay all moves except the last with `k = floor(log2(L))`, writing bits.
3. Keep the last move's index and `L` pending.
4. If another game follows, flush the pending move with `k = floor(log2(L))`.
5. At EOF, flush it with `k = min(floor(log2(L)), 8 - (bits_written % 8))`.
6. Flush complete bytes as they accumulate.

This yields O(1) state and byte-identical output to the Python decoder.

Use `pgn-reader` (streaming, low allocation) or `shakmaty::pgn`. Validate that
it accepts every PGN produced by python-chess, including games with zero moves
(`*`).

---

## 7. Milestones

Development status (2026-12-13): checks below track implementation tasks.
Release approval still requires [the acceptance gate](v1-criteria.md).
The v0 engine uses MIT-licensed cozy-chess in place of the proposed GPL
dependency. The core accepts a borrowed progress callback. The bounded
mainline parser and parallel replay are described in [architecture.md](architecture.md).
The optional nightly oracle schedule remains deferred.


Estimates assume one developer working part-time. Each milestone is a separate
branch merged into `main` after its acceptance criteria pass.

### M0 — Freeze the reference (0.5 day)

- [x] Tag the Python state `legacy-v0` before deleting anything else.
- [x] Pin the oracle dependency: create `tools/requirements-oracle.txt` with
      `chess==2.0.0`.
- [x] Add `tools/oracle.py` with `encode`, `decode` and `compare` subcommands.
- [x] Generate the initial fixture corpus (see §8).
- [x] Record SHA-256 of every fixture and of its decoded output.

**Acceptance:** `python tools/oracle.py selftest` passes on the existing
`legacy/test/` samples and on 0/1/2/…-byte inputs.

### M1 — Workspace scaffolding (0.5 day)

- [x] `cargo new --lib crates/shachofen-core`, `cargo new --bin crates/shachofen-cli`.
- [x] Workspace `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`.
- [x] `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` in CI.
- [x] `README.md` updated: status, install, usage, links to `docs/`.
- [x] `.gitignore` for `/target`, `*.pgn` outputs, `.venv`.

**Acceptance:** CI green on Linux, macOS and Windows; `cargo run -p
shachofen-cli -- --help` works.

### M2 — Bit primitives and format math (1 day)

- [x] `BitReader` / `BitWriter` with MSB-first semantics, no allocation.
- [x] `chunk_width(legal_moves: u32) -> u32` = integer `floor(log2)`.
- [x] Unit tests for bit order, cross-byte reads, truncation, zero width.
- [x] Property test: writing arbitrary `(value, width)` then reading returns
      the same value and advances the cursor correctly.

**Acceptance:** 100% branch coverage of `bits.rs`; no panics on malformed
widths.

### M3 — Rules adapter (2–3 days)

- [x] `cozy-chess` position wrapper, legal move enumeration, UCI serialization.
- [x] Lexicographic UCI sort, including promotions and castling.
- [x] `is_insufficient_material` ported/verified against python-chess.
- [x] Fifty-move and threefold-repetition detection verified against
      python-chess.
- [x] `is_terminal()` = `legal ≤ 1 || insufficient || claimable draw`.
- [x] Differential test over ≥ 10,000 random games: for each position compare
      legal move set, sorted UCI list, terminal predicate.

**Acceptance:** zero divergences on the corpus. Any known, intentional
divergence is documented in `docs/format-v0.md` and excluded by an explicit
test.

### M4 — Encoder parity (2–3 days)

- [x] Streaming encoder per §6.1.
- [x] Emit one game per terminal condition; reset the board; join with blank
      line.
- [x] Reproduce Q1 (zero-width move plays nothing) and empty-input behaviour.
- [x] `EncodeStats`.
- [x] Unit tests: 0, 1, 2, 3, 4, 7, 8, 9, 16, 255, 256 bytes; all-`0x00`,
      all-`0xFF`, random.

**Acceptance:** C4 holds against the Python encoder on all fixtures; C2 holds
for every fixture.

### M5 — Decoder parity (2–3 days)

- [x] Streaming decoder per §6.2 with pending last move.
- [x] Strict v0 mode reproducing Q2.
- [x] Reject illegal moves, malformed PGN and truncated games with typed
      errors.
- [x] Handle zero-move games.
- [x] `DecodeStats`.

**Acceptance:** C1 and C3 hold on all fixtures, including the last-move
truncation cases; decoded SHA-256 matches the oracle.

### M6 — CLI (1–2 days)

- [x] `shachofen encode <input> <output>` and `shachofen decode <input> <output>`.
- [x] `-` for stdin/stdout; never mix progress into stdout when output is `-`.
- [x] `--force` to overwrite, refuse by default.
- [x] `--quiet`, `--stats`, `--strict-v0` (decode), `--format v0`.
- [x] Atomic output: write to a temp file in the destination directory, fsync,
      rename on success; remove temp on failure.
- [x] Exit codes: `0` ok, `1` I/O, `2` usage, `3` invalid PGN/format,
      `4` illegal move/rules.
- [x] Progress on stderr only when it is a TTY.
- [x] `inspect <file.pgn>` (optional but useful): games, moves, bits, estimated
      payload size.

**Acceptance:** CLI golden tests via `assert_cmd`; no partial files on error;
`--help` documents the format and exit codes.

### M7 — Verification suite (2–3 days)

- [x] Checked-in fixture corpus (§8) with SHA-256 manifest.
- [x] Differential harness: Python oracle ↔ Rust for every fixture in both
      directions.
- [x] Property test: `rust_decode(rust_encode(x)) == x` for arbitrary `x`.
- [x] Fuzz target `decode` (cargo-fuzz): no panic, only `Error`.
- [x] Fuzz target `pgn` parser: no panic on arbitrary bytes.
- [x] Cross-platform CI matrix.
- [ ] Optional: run the oracle on a nightly job.

**Acceptance:** ≥ 24 h fuzzing without a crash; all C1–C6 green.

### M8 — Performance (2–3 days)

- [x] Criterion benchmarks: encode/decode for 1 KiB, 1 MiB, 10 MiB.
- [x] Replace per-move `String`/`Vec<String>` with a fixed-capacity move list
      and compact sort keys.
- [x] Reuse board and PGN buffers with stack-allocated move storage.
- [x] `BufWriter` with a ≥ 1 MiB buffer; avoid intermediate `String` for SAN
      unless writing PGN.
- [x] Release profile: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`
      for the CLI.
- [x] Optional: parallel decode across games (each game decoded to a bit vector,
      concatenated in order, final trim applied once) — only if it does not
      compromise the streaming memory bound.
- [x] Publish benchmark table in `docs/architecture.md`.

**Acceptance:** encode ≥ 150 KiB/s and decode ≥ 2 MiB/s on the reference
machine; memory < 32 MiB for a 1 GiB input (streaming).

### M9 — Release and decommission (1 day)

- [ ] Version `1.0.0`, `CHANGELOG.md`, signed tag.
- [ ] GitHub Releases with prebuilt binaries (Linux x86_64/aarch64, macOS
      x86_64/aarch64, Windows x86_64).
- [ ] `cargo install shachofen` works (if publishing to crates.io).
- [ ] `legacy/` stays for one release with a deprecation note; removal is a
      separate decision.
- [x] Update `README.md`, `docs/README.md`, `docs/roadmap.md` status.

**Acceptance:** a user can download a binary and round-trip the sample corpus
without Python installed.

---

## 8. Test corpus

### 8.1 Checked-in fixtures (small)

| Fixture | Purpose |
|---------|---------|
| `empty.bin` | Q1, empty game |
| `one-byte-00.bin`, `one-byte-ff.bin` | minimal stream |
| `two-bytes-crossing.bin` | chunk crossing a byte boundary |
| `three-bytes.bin` | odd trailing bits |
| `all-zero-64.bin`, `all-ff-64.bin` | long runs of 0/1 |
| `random-256.bin` | multiple games |
| `krabs.png` (895 B) | real image, 10 games |
| `test.txt` (9 B) | tiny text |
| `pgn/empty-game.pgn` | zero-move game |
| `pgn/multi-game.pgn` | several games |
| `pgn/castling-promotion.pgn` | UCI edge cases |
| `pgn/insufficient.pgn` | material rule |
| `pgn/fifty-move.pgn` | fifty-move rule |
| `pgn/threefold.pgn` | repetition rule |
| `pgn/illegal-move.pgn` | error path |
| `pgn/truncated.pgn` | error path |

For each payload fixture, store:

- the original bytes,
- the Python-encoded PGN,
- the SHA-256 of the decoded bytes,
- the Python/python-chess version.

Large samples (`scream.mp3`, `shrek.gif`, `spongebob.gif`) are **not** committed
again; `tools/oracle.py` regenerates them from `legacy/test/` on demand and
compares hashes.

### 8.2 Test layers

1. **Unit** — bit primitives, chunk math, sort keys.
2. **Golden** — encode fixtures, compare game count + move sequences; decode
   fixtures, compare bytes and SHA-256.
3. **Differential** — Python ↔ Rust in both directions.
4. **Property** — random byte strings round-trip; random positions produce the
   same legal-move ordering as python-chess.
5. **Fuzz** — decoder and PGN parser never panic.
6. **CLI** — exit codes, atomic writes, stdin/stdout, overwrite protection.
7. **Cross-platform** — Linux/macOS/Windows CI.

---

## 9. Performance plan

### 9.1 Targets

| Stage | Encode | Decode | Memory |
|-------|--------|--------|--------|
| Python baseline | 2.7 KiB/s | 12 KiB/s | O(file + PGN) |
| M4/M5 parity | ≥ 150 KiB/s (≈ 55×) | ≥ 2 MiB/s (≈ 170×) | O(1) |
| M8 optimized | ≥ 1 MiB/s (≈ 370×) | ≥ 5 MiB/s (≈ 420×) | < 32 MiB |

### 9.2 Where the time goes

- Legal move generation and make-move: dominated by `shakmaty`.
- Sorting the move list: ~20–40 entries per ply.
- UCI string formatting: avoid in the hot path by comparing compact keys.
- PGN writing: SAN generation is expensive; only needed once per move for
  output, and cannot be avoided.
- Decoding: PGN parsing/SAN parsing dominates.

### 9.3 Optimizations, in order

1. Fixed-capacity move list (`SmallVec` or a custom `[Move; 256]`) and
   `sort_unstable_by_key`.
2. Compact sort key `(from, to, promotion)` instead of `String` allocation;
   verify against lexicographic UCI in tests.
3. Reuse `Position`/`PositionHistory` and buffers across plies.
4. `BufWriter` with a large buffer; write games incrementally.
5. Avoid `format!` in the hot loop; use `write!` into a reused buffer.
6. LTO + `codegen-units = 1`.
7. Parallel decode only if memory stays bounded; benchmark before merging.

---

## 10. Risks and mitigations

| Risk | Likelihood | Impact | Mitigation |
|------|-----------|--------|------------|
| `shakmaty` draw/material semantics differ from python-chess | High | Corrupt game boundaries → C2/C3 fail | Port predicates explicitly; differential-test 10k+ positions; document divergences |
| PGN parser rejects valid python-chess output | Medium | C3 fails | Test against every fixture; fall back to `shakmaty::pgn`; add lenient mode |
| UCI castling/promotion formatting differs | Medium | Move order mismatch | Explicit tests for all special moves; compare sorted lists |
| Threefold repetition history mismatch | Medium | Wrong game boundary | Use full position history, not just hash counters; compare on real games |
| Zero-width move quirk mishandled | Medium | Empty/forced inputs differ | Dedicated tests for Q1/Q2 |
| Streaming decoder mishandles last-move truncation | Medium | Last byte corrupted | Pending-last-move design; fixtures that end mid-chunk |
| Scope creep (v2 format, GUI) | Medium | Delays parity | Freeze v0 first; v2 in a separate milestone |
| Oracle version drift | Low | False failures | Pin `chess==2.0.0`; record version in fixtures |
| Windows path/atomic-rename differences | Low | CLI failures | CI on Windows; `tempfile` + `persist` |

---

## 11. Timeline (part-time, one developer)

| Week | Milestones | Outcome |
|------|-----------|---------|
| 1 | M0, M1, M2 | frozen oracle, workspace, bit primitives |
| 2 | M3 | rules adapter with parity tests |
| 3 | M4, M5 | encoder + decoder parity |
| 4 | M6, M7 | CLI, differential/fuzz suite |
| 5 | M8, M9 | performance, release |
| buffer | — | divergence fixes, docs |

Total: **≈ 4–5 weeks**. The critical path is M3 (rules parity); everything else
is mechanical once the rules adapter is trusted.

Format v2 is a **separate project after 1.0**; its own milestones and estimates
are in [§13.10](#1310-v2-milestones). Do not start format v2 before the 1.x line
reaches parity, because v2 builds on the streaming and rules infrastructure.

---

## 12. Definition of done

The authoritative, testable release gate is
[`docs/v1-criteria.md`](v1-criteria.md). The list below is a summary; if the two
disagree, `v1-criteria.md` wins.

- [ ] C1–C6 pass in CI on Linux, macOS and Windows.
- [ ] Differential harness green on the full fixture corpus and ≥ 10,000 random
      inputs.
- [ ] 24 h fuzzing without a crash.
- [ ] Benchmarks meet the M8 targets and are published.
- [ ] Memory stays bounded on a 1 GiB input.
- [ ] `shachofen --help` and `docs/` explain the format, CLI and exit codes.
- [ ] `legacy/` is frozen, tagged and documented as the reference.
- [ ] Release binaries available for the three major platforms.
- [ ] No `unwrap`/`expect`/`panic!` on user-controlled paths.
- [ ] `cargo clippy -- -D warnings` and `cargo fmt --check` are clean.

---

## 13. Format v2 — encrypted, authenticated, error-corrected (post-1.0)

> **Status:** design only. v2 is a separate major format. It must be opt-in,
> must never change the behaviour of `--format v0`, and must not be advertised
> as stable before its specification, test vectors and an external crypto
> review exist.

v0 is a steganographic encoding with **no confidentiality and no integrity**.
v2 adds both, plus a real container header, better capacity and per-chunk error
recovery. The four pillars are:

1. **AEAD encryption** — ChaCha20-Poly1305 or AES-256-GCM over the payload.
2. **Container header** — magic, version, original length, CRC.
3. **Arithmetic coding** — use the full `log2(L)` bits per move instead of
   `floor(log2(L))`.
4. **Chunked error correction** — per-chunk integrity plus Reed–Solomon
   erasure recovery.

### 13.1 Goals and non-goals

**Goals**

- Confidentiality: without the key, the payload cannot be recovered.
- Integrity and authenticity: any modification, reordering, truncation or
  chunk deletion is detected.
- Accidental-corruption detection even in unencrypted mode.
- A versioned, self-describing container that can evolve.
- Higher capacity than v0 for the same PGN size.
- Recovery from a bounded number of lost/corrupted chunks.
- Streaming encode/decode, bounded memory, random access by chunk.
- Automatic detection of v0 vs v2 on decode; v0 support forever.

**Non-goals**

- Hiding that a PGN contains a payload, or hiding its approximate size.
- Protection against a compromised endpoint, key theft, or a malicious
  encoder.
- Post-quantum cryptography (future work; the header leaves room for a new
  cipher-suite ID).
- DRM, access control, or key escrow.
- Making v0 confidential. v0 remains decodable by anyone, by design.

### 13.2 Threat model

The v2 adversary:

- has the PGN and knows the format;
- may modify, reorder, duplicate, truncate or delete games;
- may try to downgrade v2 to v0 or to a weaker cipher suite;
- does **not** have the key or passphrase;
- cannot break the underlying AEAD, KDF or hash primitives.

v2 protects against modification, reordering, truncation, deletion and
downgrade. It does **not** protect against:

- traffic analysis (payload size, chunk count, timing);
- a compromised machine, keylogger, memory dump or stolen key;
- an attacker who can influence the encoder's randomness;
- loss of the key (there is no recovery mechanism).

Padding to a fixed chunk size is available as an option to reduce size
leakage, but it is not a substitute for an anonymity system.

### 13.3 Container layout

All v2 metadata is carried **inside the bitstream**, not in PGN tags. PGN tags
are hints for fast detection and random access only; they are never trusted.

#### Global header (64 bytes, little-endian)

| Offset | Size | Field | Notes |
|-------:|-----:|-------|-------|
| 0  | 4  | magic | ASCII `SCHF` |
| 4  | 1  | version | `2` |
| 5  | 1  | flags | bit 0 encrypted, bit 1 ECC, bit 2 compressed, bit 3 padded |
| 6  | 1  | cipher suite | `0` none, `1` ChaCha20-Poly1305, `2` AES-256-GCM |
| 7  | 1  | KDF | `0` none, `1` Argon2id |
| 8  | 4  | plaintext chunk size | default 64 KiB |
| 12 | 4  | data chunk count | excludes parity chunks |
| 16 | 8  | original payload length | bytes |
| 24 | 4  | ECC group size | data chunks per group, `0` = disabled |
| 28 | 4  | ECC parity chunks per group | `0` = disabled |
| 32 | 16 | KDF salt | random per encode |
| 48 | 12 | base nonce | random per encode |
| 60 | 4  | header CRC32C | computed with this field zeroed |

The total number of chunks is derivable and is not stored separately:

```
total = data_chunk_count + ceil(data_chunk_count / ecc_group_size) * ecc_parity_per_group
```

(When ECC is disabled, `total = data_chunk_count`.) The last data group is
zero-padded to the group size, so every group contributes exactly
`ecc_parity_per_group` parity chunks.

If `flags` marks the payload as compressed, v2.0 uses **zstd**; the compressed
size of each chunk is its `plaintext length`, while the global `original payload
length` is the uncompressed size.

The global header is encoded as its **own range-coded segment** at the start of
the bitstream, before the first chunk. It is not part of any chunk and is not
ECC-protected: its CRC detects accidental corruption, and in encrypted mode it
is authenticated as AAD of every chunk.

#### Per-chunk header (20 bytes)

Each chunk is a self-contained unit: header, ciphertext, AEAD tag (when
encrypted), then its games. The header is authenticated as AEAD associated
data; in unencrypted mode its own CRC detects accidental corruption.

| Offset | Size | Field |
|-------:|-----:|-------|
| 0  | 4  | chunk index |
| 4  | 4  | plaintext length (last chunk may be shorter) |
| 8  | 4  | ciphertext length |
| 12 | 4  | CRC32C of the ciphertext (equals the plaintext CRC in unencrypted mode) |
| 16 | 4  | CRC32C of this header, computed with this field zeroed |

The 16-byte AEAD tag is appended after the ciphertext, not stored in the
header. In unencrypted mode the tag is absent and `ciphertext length` equals
`plaintext length`.

The CRC in the clear header is computed over **ciphertext**, not plaintext.
This avoids leaking a plaintext checksum that could be used to confirm guesses
about low-entropy content. If a plaintext checksum is needed, it belongs inside
the AEAD-protected plaintext, never in the clear header.

A chunk payload is `header || ciphertext || tag`. For ECC, the encoder pads the
payload with zeros to the fixed RS block size before computing parity; the
padding is implicit and is reconstructed by the decoder. It is never written to
the PGN.

The nonce is derived deterministically:

```
nonce_i = (base_nonce + i) mod 2^96
```

where `i` is the chunk index (including parity chunks). A fresh random
`base_nonce` is generated for every encode. Reusing a key with a reused
`base_nonce` is forbidden and must be rejected by the encoder's tests.

`AAD = global_header || per_chunk_header`. This binds the version, flags, cipher
suite, KDF parameters, chunk index, chunk count, lengths and CRCs, so
reordering, truncation, duplication and downgrade attacks fail authentication.

### 13.4 Encryption

**Default: ChaCha20-Poly1305** (RFC 8439).

- 256-bit key, 96-bit nonce, 128-bit tag.
- Constant-time in portable software; no AES-NI requirement.
- Crates: `chacha20poly1305` + `aead` (RustCrypto), never a hand-written
  construction.

**Optional: AES-256-GCM.**

- Same key/nonce/tag sizes.
- Preferable on CPUs with AES-NI / ARMv8 crypto extensions.
- Crate: `aes-gcm`.
- Selected by the cipher-suite ID in the header; the decoder rejects an
  unknown or unsupported suite rather than guessing.

**Key sources**

1. Passphrase → **Argon2id**:
   - 16-byte random salt stored in the header;
   - v2.0 fixes `m = 64 MiB`, `t = 3`, `p = 1`, 32-byte output; a future KDF ID
     can define different parameters without changing the header layout;
   - crate: `argon2`.
2. Raw 32-byte key from `--key-file` or `SHACHOFEN_KEY`, never from a
   command-line argument (visible in `ps` and shell history).

**Key handling**

- Keys and passphrases are wrapped in `secrecy` and zeroized with `zeroize`.
- Never log keys, derived keys, nonces or plaintext.
- Error messages must not distinguish "wrong key" from "corrupted ciphertext"
  more than necessary (both are authentication failures).
- A lost key means unrecoverable data; this is documented in `--help` and the
  README.

**Pipeline**

```
plaintext
  → optional zstd compression (before encryption)
  → fixed-size chunks
  → AEAD encrypt (global + chunk header as AAD)
  → Reed–Solomon parity over encoded chunk payloads
  → arithmetic coding into chess games
```

Compression is optional and must happen **before** encryption. The compressed
length is stored in the chunk header.

### 13.5 Header and integrity

- The global header is plaintext but authenticated: it is part of the AAD of
  every chunk.
- `CRC32C` (Castagnoli) detects accidental corruption and protects the
  unencrypted mode. It is computed over the ciphertext (which equals the
  plaintext in unencrypted mode) and is **not** a security control; the AEAD tag
  is authoritative when encryption is enabled. A plaintext checksum, if needed,
  is stored inside the authenticated plaintext, never in the clear header.
- The header CRC is verified before any allocation based on header lengths, and
  lengths are sanity-checked against a configured maximum.
- Unknown `version`, `flags`, `cipher suite` or `KDF` values are a hard error.
- The decoder never falls back to v0 because a v2 header looks wrong; the user
  must pass `--format v0` explicitly.
- A PGN tag such as `[Shachofen "2"]` may be used to pick the parser quickly,
  but the authenticated header is the source of truth.

### 13.6 Chunking, streaming and random access

- The payload is split into fixed-size plaintext chunks (default **64 KiB**,
  configurable 4 KiB–1 MiB).
- Each chunk is encoded independently: it starts from the initial position and
  may span one or more PGN games. Every game starts from the initial position.
- Segment boundaries are game boundaries: the global header segment and every
  chunk start in a new game, and no game contains data from two segments. This
  lets the decoder stop at the exact segment length and ignore the range
  coder's final flush bits without affecting the next segment.
- The chunk header carries the exact byte length of the chunk payload. The
  range decoder stops once it has produced that many bytes; there is no global
  "last game" special case and no dependency on the byte alignment of the
  previous chunk.
- Chunk index and count allow:
  - ordering and gap detection;
  - parallel decoding;
  - resuming an interrupted decode;
  - recovering only the damaged chunks.
- Suggested PGN tags (hints only): `[Shachofen "2"]`, `[Chunk "i/n"]`,
  `[Seq "j/m"]`. A missing or tampered tag causes a chunk failure, never silent
  corruption.
- A corrupted game invalidates its chunk only. The rest of the file remains
  decodable.
- The v2 wire format is frozen at **2.0.0** (after V2-M5). V2-M1…V2-M4 use an
  internal draft version and are not released.

### 13.7 Arithmetic coding

v0 wastes up to one bit per move because it uses `floor(log2 L)` instead of
`log2 L`. v2 replaces the fixed-width index with a **uniform range coder**:

- the model is uniform over the `L` legal moves (no adaptive probabilities);
- each move consumes an interval of width `1/L`;
- the payload is treated as a binary fraction: the encoder emits move indices
  with probability `1/L`, and the decoder reconstructs the same fraction. This
  is uniform-model arithmetic coding, not a per-bit binary coder (which would
  give no gain);
- the expected cost is `log2(L)` bits per move, about **+0.5 bit/move** and
  **10–15% more capacity** than v0;
- integer-only 64-bit range coder with byte renormalization; no floating point;
- deterministic test vectors, because encoder and decoder must agree exactly;
- the chunk payload is a byte string whose exact length is stored in the chunk
  header.

Alternative considered: mixed-radix big-integer coding. It is optimal but
quadratic in the chunk size and memory-heavy; rejected for streaming.

v0 and v2 bitstreams are **not** compatible. The version gate is absolute.

### 13.8 Error correction

Corruption in a PGN usually destroys or shifts a whole game, not an isolated
bit. Therefore v2 uses **chunk-level erasure coding**, not bit-level ECC:

- group `k` data chunks with `m` parity chunks (default `k = 8`, `m = 2`,
  i.e. 25% overhead; configurable, `m = 0` disables ECC);
- Reed–Solomon over GF(256), systematic, via an audited crate such as
  `reed-solomon-erasure`;
- each chunk payload (header, ciphertext, tag) is padded to a fixed RS block
  size before parity is computed; the original plaintext length stays in the
  chunk header;
- parity is computed over the **encoded chunk payload** (header, ciphertext,
  tag), so it leaks no plaintext;
- parity chunks are encoded as ordinary chunks with their own indices, carry a
  CRC, and are not encrypted; their correctness is ultimately validated by
  re-checking the AEAD tag/CRC of every recovered data chunk;
- on decode, a chunk whose CRC or AEAD tag fails is treated as an **erasure**;
  the group is recovered from parity, then the recovered chunk is verified
  again;
- if the number of erasures exceeds `m`, decoding fails with an explicit list
  of missing/corrupt chunks. It never emits partial output silently.

Small files may disable ECC automatically. Fountain codes (RaptorQ) are a
possible future extension for very large archives, but are out of scope for
v2.0.

### 13.9 CLI and API

```sh
# Encrypt and encode (passphrase prompt on the TTY)
shachofen encode --format v2 --ecc 2 input.bin output.pgn

# Or use a raw key file
shachofen encode --format v2 --key-file key.bin input.bin output.pgn

# Decrypt and decode
shachofen decode --key-file key.bin output.pgn recovered.bin

# Inspect metadata without the key
shachofen inspect --format v2 output.pgn
```

Rules:

- `--format v0 | v2 | auto`; v0 remains the default in 1.x and 2.x, v2 is
  opt-in.
- Passphrases are read from the TTY, `--passphrase-file` or a documented
  environment variable — never from `--passphrase <value>`.
- `inspect` shows header fields, the chunk table and CRC/presence status; AEAD
  authentication requires the key and is reported only when one is supplied.
  It never prints plaintext.
- Exit codes extend the 1.x table: `5` authentication failure, `6` unrecoverable
  corruption, `7` missing/invalid key.
- The core API gains `encode_v2`/`decode_v2` or a `Format` enum; v0 functions
  keep their signatures.

### 13.10 v2 milestones

| ID | Milestone | Deliverable | Estimate |
|----|-----------|-------------|---------:|
| V2-M0 | Spec + threat model | this section expanded into `docs/format-v2.md`, test vectors, wire-format review | 2 d |
| V2-M1 | Container + chunking | header, CRC32C, chunk table, v2 round-trip without crypto | 3–4 d |
| V2-M2 | AEAD + KDF | ChaCha20-Poly1305, optional AES-256-GCM, Argon2id, key handling, nonce tests | 3–4 d |
| V2-M3 | Arithmetic coder | uniform range coder, test vectors, capacity benchmark | 3–4 d |
| V2-M4 | Erasure coding | RS groups, parity chunks, recovery and failure tests | 3–4 d |
| V2-M5 | Hardening + release | fuzzing, tamper tests, external crypto review, docs, release | 1–2 wk |

Total: **≈ 4–6 weeks** plus the external review. The format must not ship as
"stable" before that review.

### 13.11 Security acceptance tests

- Round-trip with and without encryption, with and without ECC.
- Tamper matrix: flip a bit in a move, reorder chunks, duplicate a chunk,
  delete a game, truncate the PGN, corrupt the header, downgrade the version,
  swap cipher-suite IDs.
  Every case must fail closed with the documented exit code.
- Nonce uniqueness: encoding the same input twice must produce different
  ciphertext and different base nonces.
- Known-answer tests for Argon2id, ChaCha20-Poly1305, AES-256-GCM and the range
  coder.
- Wrong key and corrupted ciphertext produce the same class of error.
- Fuzz targets: v2 header parser, chunk reassembler, range decoder, ECC
  recovery.
- `cargo deny` / `cargo audit` clean; no `unsafe` in our crates; keys zeroized.
- No plaintext or key material in logs, error messages or `Debug` output.

### 13.12 Compatibility and migration

- v0 decode is supported forever and remains covered by CI.
- v2 encode is opt-in (`--format v2`); v0 remains the default in 1.x and 2.x.
- v2 decode is selected by the `[Shachofen "2"]` PGN tag (a hint) or by an
  explicit `--format v2`; the authenticated header then confirms the version.
  If the tag is missing or tampered, auto-detection fails closed rather than
  guessing.
- A v0 PGN is never reinterpreted as v2, and vice versa.
- The Python reference remains the v0 oracle; v2 has its own independent test
  vectors and does not need Python for compatibility.
- If v2 later becomes the default, `--format v0` remains the escape hatch and
  is documented in `--help`.

### 13.13 Known limitations to document

- PGN size still reveals the approximate payload size unless padding is used.
- Number of games and game lengths leak information about chunking.
- Losing the key loses the data; there is no recovery.
- ECC protects against a bounded number of erased chunks, not against a
  malicious editor who rewrites the whole file.
- v2 is not a replacement for a general-purpose encrypted archive; it is a
  chess-PGN carrier with authenticated encryption.

---

## 14. Versioning and release policy

> There are **two independent version axes**: the wire format and the tool
> release. Do not mix them. The project also uses generation labels informally,
> but they are never a substitute for either axis.

### 14.1 Terms

| Term | Values | Meaning |
|------|--------|---------|
| **Format version** | `v0`, `v2`, `v3`, … | the bitstream / container format; a single integer |
| **Release version** | `0.x.y`, `1.x.y`, `2.x.y` | SemVer of the binary, CLI and library API |
| **Generation** (informal) | gen 0, gen 1, gen 2 | documentation shorthand only |

Mapping:

| Generation | Implementation | Format(s) | Release line |
|-----------:|----------------|-----------|--------------|
| 0 | Python reference in `legacy/` | v0 | tag `legacy-v0` (no SemVer) |
| 1 | Rust rewrite | v0 | `1.x.y` |
| 2 | Rust + encrypted format | v0 and v2 | `2.x.y` |

**There is no format v1.** The Rust rewrite is a new *implementation* of format
v0; it does not change the bitstream, so it does not get a format version. The
next format after v0 is v2, which keeps the format number aligned with the
generation that introduces it. "v1" in prose always means the first Rust
generation, never a wire format.

### 14.2 Format version rules

- Format versions are integers, assigned only when the wire format changes.
  There is no `format v2.1`; a change to v2 becomes `format v3`.
- **v0 is frozen** at the `legacy-v0` tag. It is decoded forever and is never
  modified. A bug fix that changes v0 output requires a new format, not a patch.
- **v2 is frozen at release `2.0.0`** (after milestone V2-M5). Before that,
  V2-M1…V2-M4 use an internal draft version and are not released.
- A tool release may support several formats; the support matrix is in §14.5.
- `--format v0 | v2 | auto` selects the format. `auto` uses the
  `[Shachofen "2"]` PGN tag as a hint and confirms it with the authenticated
  header. Unknown or unsupported formats are a hard error; the decoder never
  guesses and never silently downgrades.
- The v2 header stores the format version. v0 has no header; a PGN without the
  v2 marker is treated as v0.

### 14.3 Release version rules (SemVer)

**MAJOR** — breaking change:

- changing the v0 bitstream, move ordering, game-splitting predicate or
  last-move rule;
- changing the default encode format;
- removing a CLI flag or changing its meaning, exit codes or stdio behaviour;
- changing library API signatures or semantics;
- introducing a new format generation (even if it is opt-in), because it adds a
  new compatibility surface and new dependencies;
- changing a failure mode from fail-closed to fail-open.

**MINOR** — backward-compatible:

- new CLI flags or library functions;
- performance improvements;
- new diagnostics, `inspect` fields or documentation;
- dependency upgrades that do not change output;
- an MSRV increase (announced; see §14.6).

**PATCH** — fixes only:

- bug fixes that do not intentionally change valid output;
- security fixes;
- documentation and metadata fixes.

Pre-1.0 (`0.x.y`) is the Rust preview line: format v0 only, no stability
promise, and breaking changes may happen in any `0.x` release. `1.0.0` is the
first stable Rust release and supports format v0 only. `2.0.0` adds format v2
as an opt-in format; v0 remains the default and remains fully supported.
`3.0.0` is reserved for format v3 or another breaking change.

A new format generation is deliberately a **MAJOR** release even when it is
opt-in. This keeps the tool major version and the format generation aligned and
makes the support boundary obvious to users.

### 14.4 Release order, tags and artifacts

1. Tag `legacy-v0` — freeze the Python reference and its fixtures.
2. `1.0.0-rc.N` → `1.0.0` — stable Rust, format v0 only.
3. `2.0.0-rc.N` → `2.0.0` — format v2 opt-in, v2 wire format frozen.
4. `3.0.0` — future format v3 or breaking change.

Rules:

- Git tags are `vX.Y.Z` (for example `v1.0.0`, `v2.0.0-rc.1`) and are signed.
- `--version` prints the tool version, the supported formats and the git commit.
- `CHANGELOG.md` follows *Keep a Changelog*; every release has notes and
  checksums for the binaries.
- The tool version is **not** embedded in the PGN. Only the format version is
  authoritative. A PGN tag may carry a tool hint, but it is never trusted.

### 14.5 Compatibility matrix

| Tool | format v0 | format v2 |
|------|:---------:|:---------:|
| Python 0.x (`legacy/`) | encode + decode | not supported |
| Rust 1.x | encode + decode | not supported; detects the marker and refuses |
| Rust 2.x | encode + decode | encode + decode |

Rules:

- A v0 PGN produced by any v0-capable tool decodes in any other v0-capable tool
  (C1–C4 in §2).
- Rust 1.x detects the `[Shachofen "2"]` marker and refuses a v2 PGN. If the
  marker is stripped, a v2 PGN is indistinguishable from v0 and may decode to
  garbage; this is documented, not a supported path.
- Python 0.x has no v2 awareness at all. Feeding it a v2 PGN makes it attempt a
  v0 decode and produce garbage. This is a documented limitation; do not do it.
- Rust 2.x decodes both formats. `--format v2` on a v0 PGN is an error, not a
  fallback.
- v0 remains the default encode format. v2 requires an explicit `--format v2`
  and a key; it is never selected implicitly for encoding.

### 14.6 Deprecation and support

- CLI flags are deprecated in a MINOR release with a warning and removed in the
  next MAJOR. They are never removed silently.
- Format v0 **decode is never removed**, regardless of the tool version.
- The Python reference is frozen. It receives no new features; a critical
  security fix is applied only if it does not change v0 output, otherwise the
  limitation is documented and the fix lands in Rust.
- MSRV may increase in a MINOR release. It is pinned in `rust-toolchain.toml`
  and announced in the changelog; it is not treated as a breaking change.
- Security support follows [`SECURITY.md`](../SECURITY.md): the latest release
  and `main`.
- Dependency security patches ship in PATCH releases; major dependency upgrades
  ship in MINOR or MAJOR releases with a compatibility test run.

### 14.7 Release checklist

- [ ] `Cargo.toml` version bumped; `Cargo.lock` committed.
- [ ] `CHANGELOG.md` entry written.
- [ ] `--version` reports the correct tool version and format list.
- [ ] v0 compatibility suite passes (C1–C6).
- [ ] v2 suite passes, if this is a 2.x release.
- [ ] `docs/README.md` status and this roadmap are updated.
- [ ] `SECURITY.md` supported versions are updated.
- [ ] Tag is signed; release notes and binary checksums are published.
- [ ] Upgrade and downgrade behaviour is tested against the previous release.
