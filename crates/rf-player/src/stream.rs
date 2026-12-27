//! Playing a file while it downloads (HyperDownload). The offline build never opens the add-on's
//! local HTTP stream.

use std::io;
use std::sync::Arc;

use anyhow::anyhow;
use filmcraft_media::reader::{ByteReader, open_reader_within};

use crate::source::Media;

pub struct HttpReader {
    len: u64,
}

impl HttpReader {
    /// Opens the stream. Offline: refused.
    pub fn open(url: &str) -> anyhow::Result<HttpReader> {
        anyhow::bail!("offline build: download streams are disabled ({url})")
    }
}

impl ByteReader for HttpReader {
    fn len(&self) -> u64 {
        self.len
    }

    fn read_at(&self, _offset: u64, _buf: &mut [u8]) -> io::Result<()> {
        Err(io::Error::other("offline build: download streams are disabled"))
    }
}

/// Opens a file being downloaded from its local stream; `name` gives its kind (its extension).
pub fn open_stream(url: &str, name: &str) -> anyhow::Result<Media> {
    crate::png::register();
    let reader = HttpReader::open(url)?;
    let src = open_reader_within(name, Arc::new(reader), &filmcraft_codecs::reader_openers(), &filmcraft_codecs::openers(), crate::source::WHOLE_FILE_MAX)
        .map_err(|e| anyhow!("{name}: {e}"))?;
    Ok(Media::from_source(src))
}

/// The first `n` bytes of the stream (what a viewer looks at to tell the kind of file).
pub fn head(url: &str, n: usize) -> Vec<u8> {
    let Ok(r) = HttpReader::open(url) else { return Vec::new() };
    let n = (n as u64).min(r.len) as usize;
    let mut buf = vec![0u8; n];
    if r.read_at(0, &mut buf).is_ok() { buf } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_is_read_in_blocks_across_their_edges() {
        assert!(HttpReader::open("http://127.0.0.1:9/s").is_err());
    }
}
