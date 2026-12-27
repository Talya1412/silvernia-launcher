//! Bounded display-only cover reads. No image decoding or file mutation.
use super::LO;
use std::io::Read;
use std::path::Path;

fn read_limited(reader: impl Read) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    // Limit the actual read too, even if the file grows after metadata checks.
    reader.take(LO + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= LO).then_some(data)
}

pub(super) fn read(path: &Path) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > LO {
        return None;
    }
    let f = std::fs::File::open(path).ok()?;
    let opened = f.metadata().ok()?;
    if !opened.is_file() || opened.len() > LO {
        return None;
    }
    read_limited(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{self, Cursor},
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static SEQ: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "sln-cover-byte-test-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn accepts_empty_and_small_bytes_without_decoding_or_rewriting() {
        let f = Fixture::new();
        let p = f.0.join("cover.webp");
        for bytes in [b"".as_slice(), b"\x00\xffsample"] {
            fs::write(&p, bytes).unwrap();
            assert_eq!(read(&p).unwrap(), bytes);
            assert_eq!(fs::read(&p).unwrap(), bytes);
        }
    }

    #[test]
    fn exact_limit_file_is_preserved_byte_for_byte() {
        let f = Fixture::new();
        let p = f.0.join("cover.png");
        let mut input = vec![0x22; LO as usize];
        input[0] = 7;
        *input.last_mut().unwrap() = 9;
        fs::write(&p, &input).unwrap();
        let got = read(&p).unwrap();
        assert!(got == input);
    }

    #[test]
    fn one_byte_over_is_omitted_without_affecting_a_valid_sibling() {
        let f = Fixture::new();
        let big = f.0.join("over.webp");
        let small = f.0.join("valid.webp");
        fs::File::create(&big).unwrap().set_len(LO + 1).unwrap();
        fs::write(&small, [1, 2, 3]).unwrap();
        assert!(read(&big).is_none());
        assert_eq!(read(&small).unwrap(), [1, 2, 3]);
        assert_eq!(fs::metadata(&big).unwrap().len(), LO + 1);
    }

    #[test]
    fn missing_and_nonregular_path_are_omitted() {
        let f = Fixture::new();
        assert!(read(&f.0.join("missing")).is_none());
        assert!(read(&f.0).is_none());
    }

    #[test]
    fn growing_source_is_read_only_until_the_first_excess_byte() {
        struct More<'a>(&'a mut usize);
        impl Read for More<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                buf.fill(1);
                *self.0 += buf.len();
                Ok(buf.len())
            }
        }
        let mut count = 0;
        assert!(read_limited(More(&mut count)).is_none());
        assert_eq!(count, LO as usize + 1);
        let exact = vec![3; LO as usize];
        assert!(read_limited(Cursor::new(&exact)).unwrap() == exact);
    }
}
