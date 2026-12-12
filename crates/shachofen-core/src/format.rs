#[derive(Default, Debug, Clone, Copy)]
pub enum Format {
    #[default]
    V0,
}
pub fn chunk_width(n: u32) -> u32 {
    n.checked_ilog2().unwrap_or(0)
}
