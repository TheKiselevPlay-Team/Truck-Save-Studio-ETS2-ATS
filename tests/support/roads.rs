//! A tiny synthetic HashFS v2 archive with one sector. No game data.
use anyhow::Result;
use flate2::{Compression, write::ZlibEncoder};
use std::{io::Write, path::Path};

fn compressed(data: &[u8]) -> Result<Vec<u8>> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(data)?;
    Ok(z.finish()?)
}

pub fn write_map(path: &Path, map: &str, items: &[(u32, u64, u8, bool)]) -> Result<()> {
    let mut sector = Vec::new();
    for n in [907u32, 0x750461, 0, 3, items.len() as u32] {
        sector.extend(n.to_le_bytes());
    }
    for &(kind, id, guard, hidden) in items {
        let start = sector.len();
        sector.extend(kind.to_le_bytes());
        sector.extend(id.to_le_bytes());
        sector.resize(start + 52, 0);
        let flags = if kind == 3 {
            u32::from(hidden) << 25
        } else {
            (u32::from(hidden) << 17) | (u32::from(guard) << 8)
        };
        sector.extend(flags.to_le_bytes());
        sector.push(0);
        if kind == 3 {
            sector.resize(start + 57 + 212, 0);
            sector[start + 58] = guard;
        } else {
            sector.resize(start + 57 + 46, 0);
        }
    }
    sector.extend([0u8; 8]); // no nodes or visible-area children
    let file = "sec+0000-0001.base";
    let folder = format!("map/{map}");
    let mut listing = vec![1, 0, 0, 0, file.len() as u8];
    listing.extend(file.as_bytes());
    let mut table = Vec::new();
    let mut meta = Vec::new();
    let mut out = vec![0u8; 512];
    for (i, (key, data)) in [
        (folder.clone(), listing),
        (format!("{folder}/{file}"), sector),
    ]
    .into_iter()
    .enumerate()
    {
        let j = meta.len() as u32 / 4;
        table.push((cityhash_102_rs::city_hash_64(key.as_bytes()), j));
        let packed = compressed(&data)?;
        for word in [
            ((129 - i as u32) << 24) | (j + 1),
            packed.len() as u32 | (1 << 28),
            data.len() as u32,
            0,
            out.len() as u32 / 16,
        ] {
            meta.extend(word.to_le_bytes());
        }
        out.extend(packed);
        out.resize(out.len().next_multiple_of(16), 0);
    }
    table.sort_unstable();
    let mut entries = Vec::new();
    for (hash, index) in table {
        entries.extend(hash.to_le_bytes());
        entries.extend(index.to_le_bytes());
        entries.extend(1u32.to_le_bytes());
    }
    let entries = compressed(&entries)?;
    let meta = compressed(&meta)?;
    out[..12].copy_from_slice(b"SCS#\x02\0\0\0CITY");
    for (i, n) in [
        2,
        entries.len() as u32,
        10,
        meta.len() as u32,
        48,
        0,
        256,
        0,
    ]
    .into_iter()
    .enumerate()
    {
        out[12 + i * 4..16 + i * 4].copy_from_slice(&n.to_le_bytes());
    }
    out[48..48 + entries.len()].copy_from_slice(&entries);
    out[256..256 + meta.len()].copy_from_slice(&meta);
    std::fs::write(path, out)?;
    Ok(())
}
