use std::io::{self, Read, Seek, SeekFrom};

const FULL_BYTES: u64 = 4 * 1024 * 1024;
const TAIL_BYTES: u64 = 256 * 1024;

pub(super) enum Window {
    Full(Vec<u8>),
    // Includes the preceding byte, used to distinguish a leading fragment
    // from a complete first line when the window lands at a newline.
    Tail(Vec<u8>),
}

pub(super) fn read<R: Read + Seek>(r: &mut R, snapshot_len: u64) -> io::Result<Window> {
    if snapshot_len <= FULL_BYTES {
        let mut bytes = vec![0; snapshot_len as usize];
        r.read_exact(&mut bytes)?;
        return Ok(Window::Full(bytes));
    }
    let size = TAIL_BYTES + 1;
    r.seek(SeekFrom::Start(snapshot_len - size))?;
    let mut bytes = vec![0; size as usize];
    r.read_exact(&mut bytes)?;
    Ok(Window::Tail(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Counter {
        logical_pos: u64,
        read_bytes: usize,
    }
    impl Read for Counter {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            buf.fill(b' ');
            self.read_bytes += buf.len();
            self.logical_pos += buf.len() as u64;
            Ok(buf.len())
        }
    }
    impl Seek for Counter {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            let SeekFrom::Start(n) = pos else {
                panic!("only an absolute seek is needed")
            };
            self.logical_pos = n;
            Ok(n)
        }
    }
    #[test]
    fn huge_log_reads_only_a_fixed_suffix_at_the_snapshot_end() {
        let end = 64_u64 << 30;
        let mut r = Counter {
            logical_pos: 0,
            read_bytes: 0,
        };
        let Window::Tail(bytes) = read(&mut r, end).unwrap() else {
            panic!("expected tail")
        };
        assert_eq!(r.read_bytes, 256 * 1024 + 1);
        assert_eq!(bytes.len(), r.read_bytes);
        assert_eq!(r.logical_pos, end);
    }
    #[test]
    fn ignores_growth_past_snapshot_and_rejects_short_reads() {
        let mut r = io::Cursor::new(b"oldnew");
        let Window::Full(bytes) = read(&mut r, 3).unwrap() else {
            panic!("expected full")
        };
        assert_eq!(bytes, b"old");
        assert_eq!(r.position(), 3);
        assert_eq!(
            read(&mut io::Cursor::new(b"x"), 3).err().unwrap().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
