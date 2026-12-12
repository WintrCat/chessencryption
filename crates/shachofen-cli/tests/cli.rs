use assert_cmd::{Command, cargo::cargo_bin_cmd};
use std::fs;
fn cli() -> Command {
    cargo_bin_cmd!("shachofen")
}
#[test]
fn pipe() {
    let pgn = cli()
        .args(["encode", "--quiet", "--stats", "-", "-"])
        .write_stdin([0xa5])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    cli()
        .args(["decode", "--stats", "-", "-"])
        .write_stdin(pgn)
        .assert()
        .success()
        .stdout(vec![0xa5]);
}
#[test]
fn atomic() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("result");
    fs::write(&out, b"old").unwrap();
    cli().args(["encode", "-"]).arg(&out).assert().code(1);
    for (text, code) in [
        ("1. e4 e5 2. Bh6 *", 4),
        ("1. a3", 3),
        ("1. *", 3),
        ("1. a3 *", 3),
        ("", 3),
        ("[bad]\n*", 3),
    ] {
        cli()
            .args(["decode", "--force", "-"])
            .arg(&out)
            .write_stdin(text)
            .assert()
            .code(code);
        assert_eq!(fs::read(&out).unwrap(), b"old");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
    cli()
        .args(["decode", "-f", "-"])
        .arg(&out)
        .write_stdin("1. a3 a5 *")
        .assert()
        .success();
    assert_eq!(fs::read(&out).unwrap(), [0]);
}
#[test]
fn usage() {
    cli().arg("--help").assert().success();
    cli().arg("--version").assert().success();
    cli().arg("encode").assert().code(2);
    cli()
        .args(["encode", "--format", "v2", "-", "-"])
        .assert()
        .code(3);
    cli()
        .args(["decode", "-", "-"])
        .write_stdin(vec![255])
        .assert()
        .code(3);
    cli()
        .args(["decode", "-", "-"])
        .write_stdin("*")
        .assert()
        .success()
        .stdout("");
}

#[cfg(unix)]
#[test]
fn non_utf8_paths_and_missing_source() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join(std::ffi::OsStr::from_bytes(b"input-\xff"));
    let out = dir.path().join("out");
    cli().arg("encode").arg(&input).arg(&out).assert().code(1);
    assert!(!out.exists());
    fs::write(&input, [0xff]).unwrap();
    cli().arg("encode").arg(&input).arg(&out).assert().success();
    cli()
        .arg("decode")
        .arg(&out)
        .arg("-")
        .assert()
        .success()
        .stdout(vec![0xff]);
}

#[test]
fn inspect() {
    cli()
        .args(["inspect", "-"])
        .write_stdin("1. a3 a5 *")
        .assert()
        .success()
        .stdout("games=1 moves=2 bits=8 payload_bytes=1\n");
}
