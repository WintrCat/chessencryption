# Security Policy

This document explains how to report a security vulnerability in **Shachofen**
(the project formerly presented as "Chess Encryption"). It is not a claim that
the software is free of vulnerabilities, and it does not replace the format
specification and design documents linked below.

> **Important:** format v0 — the current Python reference in [`legacy/`](legacy)
> and the Rust development build — is a steganographic **encoding**, not
> encryption. It has no key, no confidentiality and no integrity protection.
> "Anyone who knows the scheme can decode a v0 PGN" is a documented property,
> not a vulnerability. Authenticated encryption is planned only for format v2;
> see [`docs/roadmap.md`](docs/roadmap.md#13-format-v2--encrypted-authenticated-error-corrected-post-10).

## Supported versions

Security reports are investigated against:

| Line | Format(s) | Status |
|------|-----------|--------|
| `main` | v0, v2 (when it lands) | development branch; fixes land here first |
| latest `2.x` release | v0 + v2 | supported once released |
| latest `1.x` release | v0 | supported once released |
| Python reference in [`legacy/`](legacy) | v0 | frozen; see below |

No release exists yet, so today the only supported target is **`main`**.
Fixes are distributed through a new release on the supported line. Backports to
older releases are not guaranteed; users should upgrade to a release containing
the fix. The versioning and support rules are defined in
[`docs/roadmap.md §14`](docs/roadmap.md#14-versioning-and-release-policy).

The Python reference in [`legacy/`](legacy) is **frozen**. It is kept as the
compatibility oracle for v0. Reports against it are still triaged, but fixes
may be limited to documentation or to the Rust implementation, because changing
the reference codec would invalidate the compatibility fixtures.

Include the release version or source commit in your report so that the
affected code can be identified unambiguously.

## Report a vulnerability

**Do not disclose an unpatched vulnerability in a public issue, pull request,
or discussion.**

Use either of these private channels:

1. **Preferred:** open the repository's
   [Security tab](https://github.com/RUdolf1517/shachofen/security) and choose
   **Report a vulnerability** to submit a private vulnerability report through
   GitHub.
2. **Fallback:** email
   [rudolfzinovev@protonmail.com](mailto:rudolfzinovev@protonmail.com).

You do not need to send the same report through both channels. Do not include
real keys, passphrases, private files or personal data unless they are essential
to the investigation; a minimal, non-sensitive reproducer is preferred.

## Scope

Reports about any default or opt-in Shachofen feature are welcome. This includes
the current Python tool, the planned Rust implementation, and the v2 format.

### Format v0 / 1.x (encoding only)

Security-relevant examples:

- writing outside the output path selected by the user, arbitrary file
  overwrite, or unsafe symlink/hard-link handling;
- unexpected permission, ownership, or privilege-boundary violations;
- crafted PGN or input causing resource exhaustion disproportionate to the
  documented limits (for example, a small PGN that expands into an
  unreasonable amount of output or memory);
- a panic, abort, or undefined behaviour reachable from untrusted input;
- bypass of release-asset checksums or binary integrity verification;
- dependency or build-system compromise.

### v2 (encrypted format)

Once v2 exists, security-relevant examples also include:

- nonce reuse, predictable nonces, or a nonce derived from attacker-controlled
  data;
- weak or incorrect key derivation (Argon2id parameters, salt handling);
- AEAD misuse, missing associated data, or authentication bypass;
- accepting a modified, reordered, duplicated or truncated chunk as valid;
- a downgrade from v2 to v0 or to a weaker cipher suite;
- plaintext, key material or derived keys leaking through logs, error
  messages, `Debug` output, core dumps or temporary files;
- a timing or side-channel leak in our code (not in the underlying audited
  primitives);
- bypass of the Reed–Solomon erasure-recovery checks;
- a missing-key or wrong-key path that emits partial plaintext.

### Out of scope

The following are documented limitations or design choices, not
vulnerabilities:

- anyone can decode a v0 PGN, because v0 is not encryption;
- v0 has no integrity check and a corrupted PGN decodes to garbage;
- a PGN reveals the approximate payload size, number of games and game lengths;
- an attacker with the key, a compromised machine, a keylogger, a memory dump,
  or physical access can read the payload;
- losing the key makes the data unrecoverable;
- chess move quality, engine strength, or the fact that the games look
  unnatural;
- theoretical weaknesses in ChaCha20-Poly1305, AES-256-GCM, Argon2id or
  CRC32C — report those to the upstream project;
- social engineering, denial of service against GitHub, or issues that require
  an already-compromised host.

A documented limitation is not by itself a vulnerability, but a way to bypass a
documented safeguard may be one.

## What to include

Provide as much of the following as is available:

- the Shachofen version or commit, operating system, architecture, and
  installation source;
- the exact command and options, including `--format` and ECC settings;
- what you expected, what happened, and the security impact;
- verbatim output or logs with secrets removed;
- a minimal reproducer, including the PGN and, where relevant, the input file
  or its SHA-256;
- whether encryption was enabled and which cipher suite was used;
- whether the issue is reproducible with a fresh key and a fresh encode.

Do not run a suspected destructive reproducer against valuable data. Use
disposable copies in a test directory. Never send a real passphrase or private
key.

## Research and coordinated disclosure

Good-faith research that respects these boundaries is welcome. Test only files
and systems you own or are authorized to test, and do not access or modify
third-party data, disrupt services, or use more exploitation than is necessary
to demonstrate the issue.

Reports are reviewed and coordinated with the reporter through validation,
remediation, and disclosure. Response and resolution times depend on the
problem; this policy does not promise a fixed response or fix SLA. We aim to
keep the reporter informed and to agree on disclosure timing. Please keep
vulnerability details and proof-of-concept material private until that
coordinated disclosure.

## Related documentation

- [Format v0 specification](docs/format-v0.md) — the current bit format and
  its known quirks.
- [Rust rewrite roadmap](docs/roadmap.md) — the 1.x plan and the v2 security
  design (AEAD, header, arithmetic coding, erasure coding).
- [Contributing](CONTRIBUTING.md) — development, testing and review rules.
- [Current architecture audit](docs/architecture.md) — what v0 does and does
  not protect.
