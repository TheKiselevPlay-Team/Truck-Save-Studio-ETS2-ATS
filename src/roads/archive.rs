//! Read only regular files and directory listings from local SCS HashFS v2 maps.
use anyhow::{Context, Result, ensure};
use flate2::{Decompress, FlushDecompress, Status};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub(super) fn num(b: &[u8], i: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        b.get(i..i + 4).context("roadFormat")?.try_into()?,
    ))
}
pub(super) fn wide(b: &[u8], i: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(
        b.get(i..i + 8).context("roadFormat")?.try_into()?,
    ))
}

fn block(file: &mut File, offset: u64, size: u32, plain: usize) -> Result<Vec<u8>> {
    let len = (size & 0x0fff_ffff) as u64;
    ensure!(
        plain <= 64 * 1024 * 1024 && len <= 64 * 1024 * 1024 && size >> 28 <= 1,
        "roadFormat"
    );
    file.seek(SeekFrom::Start(offset))?;
    let mut data = vec![0; len as usize];
    file.read_exact(&mut data)?;
    if size >> 28 == 1 {
        // Validate the stream trailer too. A truncated input can still yield
        // every expected byte of the payload before reaching the checksum.
        let mut z = Decompress::new(true);
        let mut out = Vec::with_capacity(plain + 1);
        let status = z.decompress_vec(&data, &mut out, FlushDecompress::Finish)?;
        ensure!(
            status == Status::StreamEnd && z.total_in() == len && out.len() == plain,
            "roadFormat"
        );
        Ok(out)
    } else {
        ensure!(data.len() == plain, "roadFormat");
        Ok(data)
    }
}

pub(crate) struct Archive {
    file: File,
    entries: Vec<u8>,
    meta: Vec<u8>,
}
impl Archive {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let mut h = [0u8; 48];
        file.read_exact(&mut h)?;
        ensure!(&h[..12] == b"SCS#\x02\0\0\0CITY", "roadFormat");
        // HashFS v2 stores compressed 16-byte directory index records and a
        // separate metadata table addressed in 32-bit words.
        let entries = block(
            &mut file,
            wide(&h, 28)?,
            num(&h, 16)? | 1 << 28,
            num(&h, 12)? as usize * 16,
        )?;
        let meta = block(
            &mut file,
            wide(&h, 36)?,
            num(&h, 24)? | 1 << 28,
            num(&h, 20)? as usize * 4,
        )?;
        Ok(Self {
            file,
            entries,
            meta,
        })
    }

    pub(super) fn get(&mut self, path: &str, dir: bool) -> Result<Option<Vec<u8>>> {
        self.get_limited(path, dir, 64 << 20)
    }
    pub(crate) fn get_limited(
        &mut self,
        path: &str,
        dir: bool,
        limit: usize,
    ) -> Result<Option<Vec<u8>>> {
        let key = cityhash_102_rs::city_hash_64(path.as_bytes());
        let (mut lo, mut hi) = (0, self.entries.len() / 16);
        while lo < hi {
            let m = (hi + lo) / 2;
            match wide(&self.entries, m * 16)?.cmp(&key) {
                std::cmp::Ordering::Less => lo = m + 1,
                std::cmp::Ordering::Greater => hi = m,
                std::cmp::Ordering::Equal => {
                    let j = num(&self.entries, m * 16 + 8)? as usize * 4;
                    let field = num(&self.meta, j)?;
                    ensure!(field >> 24 == 128 + u32::from(dir), "roadFormat");
                    let pos = (field & 0x00ff_ffff) as usize * 4;
                    let size = num(&self.meta, pos)?;
                    let plain = num(&self.meta, pos + 4)? as usize;
                    ensure!(plain <= limit, "archive size limit");
                    let off = u64::from(num(&self.meta, pos + 12)?) * 16;
                    return block(&mut self.file, off, size, plain).map(Some);
                }
            }
        }
        Ok(None)
    }
    pub(crate) fn list(&mut self, path: &str) -> Result<Vec<String>> {
        let Some(data) = self.get(path, true)? else {
            return Ok(vec![]);
        };
        let count = num(&data, 0)? as usize;
        ensure!(count <= 100_000, "roadFormat");
        let sizes = data.get(4..4 + count).context("roadFormat")?;
        let mut pos = 4 + count;
        let mut files = vec![];
        for &n in sizes {
            let end = pos + usize::from(n);
            files.push(std::str::from_utf8(data.get(pos..end).context("roadFormat")?)?.to_owned());
            pos = end;
        }
        ensure!(pos == data.len(), "roadFormat");
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    #[test]
    fn require_complete_zlib_stream_and_exact_block_lengths() -> Result<()> {
        let mut file = tempfile::tempfile()?;
        let data = b"sector";
        let mut writer = ZlibEncoder::new(Vec::new(), Compression::fast());
        writer.write_all(data)?;
        let packed = writer.finish()?;
        file.write_all(&packed)?;
        file.write_all(data)?;
        let n = packed.len() as u32 | 1 << 28;
        assert_eq!(block(&mut file, 0, n, data.len())?, data);
        assert!(block(&mut file, 0, n - 1, data.len()).is_err());
        assert!(block(&mut file, 0, n + 1, data.len()).is_err());
        assert!(block(&mut file, 0, n, data.len() - 1).is_err());
        assert_eq!(
            block(
                &mut file,
                packed.len() as u64,
                data.len() as u32,
                data.len()
            )?,
            data
        );
        Ok(())
    }
}
