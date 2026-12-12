# Documentation

Project documentation for **Shachofen** (Chess Encryption).

| Document | What it covers |
|----------|----------------|
| [roadmap.md](roadmap.md) | Detailed plan for rewriting the project in Rust: goals, architecture, milestones, testing, performance, risks, timeline, the full format v2 design (AEAD, header, arithmetic coding, erasure coding), and the versioning/release policy |
| [v1-criteria.md](v1-criteria.md) | Testable release gate for Rust `1.0.0` (format v0): compatibility, CLI, performance, quality, testing, documentation and release criteria |
| [format-v0.md](format-v0.md) | Normative specification of the current bit format, including quirks, the compatibility contract and the test-vector appendix |
| [architecture.md](architecture.md) | Rust codec design, local performance and the frozen Python baseline |

[Verification guide](../tools/README.md) covers the oracle, cross-language tests, benchmarks and fuzzing.

## Project policies

| Document | What it covers |
|----------|----------------|
| [SECURITY.md](../SECURITY.md) | Supported versions, private vulnerability reporting, security scope, and what v0 does **not** protect |
| [CONTRIBUTING.md](../CONTRIBUTING.md) | Compatibility rules, development setup, pull-request requirements, code style, testing and review expectations |

## Reading order

1. **New contributor:** [architecture.md](architecture.md) → [format-v0.md](format-v0.md) → [roadmap.md](roadmap.md).
2. **Implementing the Rust port:** [format-v0.md](format-v0.md) first; it is the
   contract. Then follow the milestones in [roadmap.md](roadmap.md) and check
   the release gate in [v1-criteria.md](v1-criteria.md).
3. **Using the current tool:** see [`legacy/README.md`](../legacy/README.md).
4. **Contributing or reporting a vulnerability:** [CONTRIBUTING.md](../CONTRIBUTING.md)
   and [SECURITY.md](../SECURITY.md).
5. **Checking what changed:** [CHANGELOG.md](../CHANGELOG.md).

## Status

Terms follow [roadmap.md §14](roadmap.md#14-versioning-and-release-policy):
the **format version** (`v0`, `v2`, …) is independent of the **release line**
(`0.x`, `1.x`, `2.x`).

- **Generation 0 — Python, format v0:** frozen, archived in
  [`legacy/`](../legacy), used as the compatibility oracle. There is no SemVer
  release line; it is tagged `legacy-v0`.
- **1.x (Rust, format v0):** planned. No Rust code exists yet; the roadmap is
  the source of truth for the rewrite and
  [v1-criteria.md](v1-criteria.md) defines when it is done.
- **2.x / format v2 (encrypted):** design only. AEAD, container header,
  arithmetic coding and erasure coding are specified in
  [roadmap.md §13](roadmap.md#13-format-v2--encrypted-authenticated-error-corrected-post-10).
  The full versioning policy is in
  [roadmap.md §14](roadmap.md#14-versioning-and-release-policy).
