use std::io::{self, Read, Write};

pub struct BitReader<R> {
    input: R,
    pool: u16,
    bits: u8,
    eof: bool,
}
impl<R: Read> BitReader<R> {
    pub fn new(input: R) -> Self {
        Self {
            input,
            pool: 0,
            bits: 0,
            eof: false,
        }
    }
    pub fn take_bits(&mut self, width: u8) -> io::Result<(u8, u8)> {
        if width > 8 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        while self.bits < width && !self.eof {
            let mut b = [0];
            match self.input.read(&mut b) {
                Ok(0) => self.eof = true,
                Ok(_) => {
                    self.pool = self.pool << 8 | b[0] as u16;
                    self.bits += 8;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        let n = self.bits.min(width);
        self.bits -= n;
        Ok((((self.pool >> self.bits) & ((1 << n) - 1)) as u8, n))
    }
}
pub struct BitWriter<W> {
    pub(crate) output: W,
    pool: u16,
    bits: u8,
}
impl<W: Write> BitWriter<W> {
    pub fn new(output: W) -> Self {
        Self {
            output,
            pool: 0,
            bits: 0,
        }
    }
    pub fn remaining(&self) -> u8 {
        8 - self.bits
    }
    pub fn push(&mut self, value: u8, width: u8) -> io::Result<()> {
        if width > 8 || (value as u16) >= 1 << width {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.pool = self.pool << width | value as u16;
        self.bits += width;
        if self.bits >= 8 {
            self.bits -= 8;
            self.output.write_all(&[(self.pool >> self.bits) as u8])?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    #[test]
    fn boundaries() -> io::Result<()> {
        let mut r = BitReader::new(&[0xa5, 0xff][..]);
        assert!(r.take_bits(9).is_err());
        assert_eq!(r.take_bits(0)?, (0, 0));
        assert_eq!(r.take_bits(3)?, (5, 3));
        assert_eq!(r.take_bits(8)?, (47, 8));
        assert_eq!(r.take_bits(8)?, (31, 5));
        assert_eq!(r.take_bits(1)?, (0, 0));
        let mut w = BitWriter::new(io::sink());
        assert!(w.push(2, 1).is_err());
        assert!(w.push(0, 255).is_err());
        Ok(())
    }
    proptest! {
        #[test]
        fn roundtrip(pairs in prop::collection::vec((any::<u8>(), 0u8..=8), 0..200)) {
            let mut buf = vec![];
            let mut w = BitWriter::new(&mut buf);
            let mut expected = vec![];
            for (v, n) in pairs {
                let v = v & ((1u16 << n) - 1) as u8;
                w.push(v, n)?;
                expected.push((v, n));
            }
            w.push(0, w.remaining() % 8)?;
            let mut r = BitReader::new(buf.as_slice());
            for pair in expected {
                prop_assert_eq!(r.take_bits(pair.1)?, pair);
            }
        }
    }
}
