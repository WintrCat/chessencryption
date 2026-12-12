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
