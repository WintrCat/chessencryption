use cozy_chess::util::{display_uci_move, parse_uci_move};
use shachofen_core::rules::Rules;
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lines() {
        let mut r = Rules::default();
        let line = line?;
        for token in line.split_whitespace().chain(["-"]) {
            let list = r.sorted();
            write!(out, "{}", u8::from(r.terminal(&list)))?;
            for m in list {
                write!(out, " {}", display_uci_move(&r.board, m))?;
            }
            writeln!(out)?;
            if token != "-" {
                r.push(parse_uci_move(&r.board, token).map_err(|_| "bad uci")?)?;
            }
        }
    }
    Ok(out.flush()?)
}
