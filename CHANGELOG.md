# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
for the tool release. The wire-format version is independent of the release
version; see [docs/roadmap.md §14](docs/roadmap.md#14-versioning-and-release-policy).

## [Unreleased]

### Added

- Rust development CLI for format v0 with streaming encode and decode,
  atomic file replacement, strict legacy decoding and byte statistics.
- Python oracle, fixture hashes, differential and property tests, fuzz
  targets, benchmarks and candidate packaging workflows.

- `docs/` documentation set: architecture audit, normative format v0
  specification with test vectors, Rust rewrite roadmap, and the format v2
  design.
- `docs/v1-criteria.md`: the release gate for the Rust 1.0 implementation.
- `SECURITY.md` and `CONTRIBUTING.md`.
- Versioning and release policy: format versions (`v0`, `v2`, …) are separate
  from tool releases (`0.x`, `1.x`, `2.x`); there is no format v1.
- Issue and pull-request templates.

### Changed

- The original Python implementation is frozen and moved to `legacy/`; it
  remains the compatibility oracle for format v0.
- The Python oracle dependency is pinned to `python-chess==2.0.0` for
  reproducible fixtures.

### Deprecated

- Nothing yet.

### Removed

- Nothing yet.

### Fixed

- Nothing yet.

### Security

- Format v0 is **not encryption** and provides no confidentiality or integrity.
  This is documented, not a vulnerability. Authenticated encryption is planned
  for format v2 and is not part of any current release.

## [legacy-v0]

The frozen Python reference implementation, kept for compatibility testing.
There is no SemVer release for this line; the git tag is `legacy-v0`.

[Unreleased]: https://github.com/RUdolf1517/shachofen/compare/main...HEAD
[legacy-v0]: https://github.com/RUdolf1517/shachofen/tree/legacy-v0/legacy
