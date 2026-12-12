#![forbid(unsafe_code)]
pub mod bits;
pub mod format;
pub mod rules;
pub use format::Format;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid PGN: {0}")]
    Invalid(&'static str),
    #[error("illegal move: {0}")]
    Illegal(String),
}
mod decode;
mod encode;
pub mod pgn;
pub use decode::decode;
pub use encode::encode;
use std::io::{self, Write};

#[derive(Default, Debug, Clone, Copy)]
pub struct Stats {
    pub games: u64,
    pub moves: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
}
pub type EncodeStats = Stats;
pub type DecodeStats = Stats;
pub type Progress = Stats;
pub type Callback<'a> = Option<&'a dyn Fn(&Progress)>;
#[derive(Default)]
pub struct EncodeOptions<'a> {
    pub format: Format,
    pub progress: Callback<'a>,
}
#[derive(Default)]
pub struct DecodeOptions<'a> {
    pub format: Format,
    pub strict_v0: bool,
    pub progress: Callback<'a>,
}
struct Count<T>(T, u64);
impl<T: Write> Write for Count<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.0.write(buf)?;
        self.1 = self
            .1
            .checked_add(n as u64)
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
fn add(n: &mut u64, amount: u64) -> Result<(), Error> {
    *n = n
        .checked_add(amount)
        .ok_or(Error::Invalid("counter overflow"))?;
    Ok(())
}
