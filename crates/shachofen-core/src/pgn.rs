//! Bounded parser for the standard-start, mainline PGN emitted by v0.
use crate::{Error, add};
use std::io::{BufRead, BufReader, Read};

pub enum Event<'a> {
    Start,
    Move(&'a str),
    End,
}
pub fn parse(
    input: impl Read,
    mut receive: impl FnMut(Event<'_>) -> Result<(), Error>,
) -> Result<u64, Error> {
    let mut src = BufReader::new(input);
    let mut line = String::new();
    let (mut active, mut played, mut seen) = (false, false, false);
    let mut needs_move = false;
    let mut bytes = 0;
    loop {
        line.clear();
        let n = match (&mut src).take(65537).read_line(&mut line) {
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                return Err(Error::Invalid("invalid UTF-8"));
            }
            result => result?,
        };
        if n == 0 {
            break;
        }
        if n > 65536 {
            return Err(Error::Invalid("line exceeds 64 KiB"));
        }
        add(&mut bytes, n as u64)?;
        let text = line.trim();
        if text.is_empty() || text.starts_with(';') {
            continue;
        }
        if text.starts_with('[') {
            if played || needs_move {
                return Err(Error::Invalid("missing result"));
            }
            let (name, value) = text
                .strip_suffix(']')
                .and_then(|s| s[1..].split_once(char::is_whitespace))
                .ok_or(Error::Invalid("bad tag"))?;
            let value = value.trim();
            if name.is_empty()
                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || value.len() < 2
                || !value.starts_with('"')
                || !value.ends_with('"')
                || name == "FEN"
                || name == "SetUp"
            {
                return Err(Error::Invalid("bad or unsupported tag"));
            }
            if !active {
                receive(Event::Start)?;
                active = true;
            }
            continue;
        }
        for token in text.split_ascii_whitespace() {
            if token.starts_with(';') {
                break;
            }
            if !active {
                receive(Event::Start)?;
                active = true;
            }
            if matches!(token, "*" | "1-0" | "0-1" | "1/2-1/2") {
                if needs_move {
                    return Err(Error::Invalid("move number without move"));
                }
                receive(Event::End)?;
                active = false;
                played = false;
                seen = true;
                continue;
            }
            let mut san = token;
            if let Some((number, rest)) = token.split_once('.') {
                if needs_move || number.is_empty() || !number.bytes().all(|c| c.is_ascii_digit()) {
                    return Err(Error::Invalid("bad move number"));
                }
                san = rest.strip_prefix("..").unwrap_or(rest);
                if san.is_empty() {
                    needs_move = true;
                    continue;
                }
            }
            if san.len() > 12 || !san.is_ascii() {
                return Err(Error::Invalid("bad move token"));
            }
            receive(Event::Move(san))?;
            needs_move = false;
            played = true;
        }
    }
    if active || !seen {
        return Err(Error::Invalid("empty input or missing game result"));
    }
    Ok(bytes)
}
