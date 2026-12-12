# Format v0 oracle

Run from the repository root with Python 3.12.

```sh
python -m pip install -r tools/requirements-oracle.txt
python tools/oracle.py selftest
python tools/oracle.py encode legacy/test/test.txt example.pgn
python tools/oracle.py compare example.pgn tests/fixtures/test.txt.pgn
python tools/oracle.py decode example.pgn example.decoded
```

Outputs must be new files. Compare checks mainline UCI moves and game
boundaries, ignoring headers and formatting. Decode preserves legacy behavior,
including partial output on malformed input.

Selftest verifies the manifest, golden files, lengths 0–32 and samples up to
10,000 bytes. Use `selftest --large` to include all media. The reference keeps
whole files and games in memory, so the 40 MiB GIF can take hours and many GiB.

Use `generate` to refresh payloads, their PGNs and the manifest. Review changes
against Appendix A before committing. The six rule and malformed games in
`tests/fixtures/pgn` are fixed inputs. Fifty-move and threefold end one ply
before the threshold to test prospective claims. Truncated ends after four bits.
