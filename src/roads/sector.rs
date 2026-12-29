//! SCS .base v907. Items are packed sequentially with no record lengths.
//! Consume every record and both trailing arrays before accepting any IDs.
//! Layout reference: truckermudgeon/maps, packages/clis/parser/game-files/sector-parser.ts.
use super::archive::{num, wide};
use anyhow::{Context, Result, bail, ensure};

/// Cursor over a decompressed .base sector. Even skipped arrays must fit the file.
struct Sector<'a>(&'a [u8]);
impl Sector<'_> {
    fn skip(&mut self, n: usize) -> Result<()> {
        self.0 = self.0.get(n..).context("roadFormat")?;
        Ok(())
    }
    fn count(&mut self) -> Result<usize> {
        let n = num(self.0, 0)? as usize;
        self.skip(4)?;
        Ok(n)
    }
    fn array(&mut self, stride: usize) -> Result<usize> {
        let n = self.count()?;
        self.skip(n * stride)?;
        Ok(n)
    }
    fn string(&mut self) -> Result<()> {
        let n = usize::try_from(wide(self.0, 0)?)?;
        self.skip(8)?;
        self.skip(n)
    }
    fn action(&mut self) -> Result<()> {
        for _ in 0..self.count()? {
            self.string()?;
        }
        self.array(8)?;
        self.skip(8)
    }
    fn small(&mut self) -> Result<usize> {
        let n = u16::from_le_bytes(self.0.get(..2).context("roadFormat")?.try_into()?);
        self.skip(2)?;
        Ok(usize::from(n))
    }
    fn quad(&mut self) -> Result<()> {
        let n = self.small()?;
        self.skip(10 * n)?;
        let n = self.small()?;
        self.skip(4 * n + 4)?;
        self.array(4)?;
        self.array(16)?;
        self.array(16)?;
        Ok(())
    }
    fn sign(&mut self) -> Result<()> {
        self.skip(32)?;
        let n = usize::from(*self.0.first().context("roadFormat")?);
        self.skip(1 + 24 * n)?;
        if wide(self.0, 0)? == 0 {
            return self.skip(8);
        }
        self.string()?;
        for _ in 0..self.count()? {
            let flags = *self.0.get(8).context("roadFormat")?;
            self.skip(9 + 2 * usize::from(flags & 1) + 4 * usize::from(flags & 2))?;
        }
        for _ in 0..self.count()? {
            self.skip(12)?;
            for _ in 0..self.count()? {
                let ty = self.small()?;
                self.skip(4)?;
                match ty {
                    // Terrain, buildings, models, movers, signs, patches and curves.
                    1 => self.skip(1)?,
                    2..=4 => self.skip(4)?,
                    5 => self.string()?,
                    // Services, companies, city markers and other map objects.
                    6 => self.skip(8)?,
                    _ => bail!("roadFormat"),
                }
            }
        }
        Ok(())
    }
    fn item(&mut self, roads: &mut Vec<Road>) -> Result<()> {
        // Version 907 packs a 57-byte shared header before the type-specific data.
        let kind = num(self.0, 0)?;
        let id = wide(self.0, 4)?;
        let flags = num(self.0, 52)?;
        self.skip(57)?;
        ensure!(id != 0, "roadFormat");
        match kind {
            1 => {
                // terrain including left and right mesh data
                self.skip(238)?;
                self.array(20)?;
                self.quad()?;
                self.quad()?;
                self.skip(32)?;
            }
            2 => {
                self.skip(44)?;
                self.array(4)?;
            }
            5 => {
                self.skip(24)?;
                self.array(8)?;
                self.skip(36)?;
            }
            9 => {
                self.array(8)?;
                self.skip(40)?;
                self.array(4)?;
                self.array(8)?;
            }
            36 => self.sign()?,
            39 => {
                self.skip(241)?;
                self.array(20)?;
                self.quad()?;
            }
            44 => {
                // curves with one record per active subcurve
                self.skip(36)?;
                let mask = self.count()?;
                for _ in 0..mask.count_ones() {
                    self.skip(76)?;
                    self.array(4)?;
                    self.skip(20)?;
                }
            }
            3 => {
                // road
                let guard = *self.0.get(1).context("roadFormat")?;
                self.skip(212)?;
                roads.push(Road {
                    id,
                    guard,
                    hidden: flags & (1 << 25) != 0,
                });
            }
            4 => {
                // prefab, including junctions
                self.skip(16)?;
                self.array(8)?;
                let nodes = self.array(8)?;
                self.array(8)?;
                self.skip(18 + 12 * nodes)?;
                roads.push(Road {
                    id,
                    guard: (flags >> 8) as u8,
                    hidden: flags & (1 << 17) != 0,
                });
            }
            6 => {
                self.skip(32)?;
                self.array(12)?;
            }
            7 | 35 => {
                self.skip(16)?;
                self.array(8)?;
            }
            8 => {
                self.array(8)?;
            }
            11 | 19 => self.skip(36)?,
            12 | 37 => self.skip(24)?,
            18 => self.skip(16)?,
            22 => {
                self.skip(28)?;
                self.array(8)?;
            }
            23 => {
                self.array(8)?;
                self.skip(8)?;
            }
            34 => {
                // Trigger actions can have optional overrides.
                self.array(8)?;
                let nodes = self.array(8)?;
                for _ in 0..self.count()? {
                    self.skip(8)?;
                    let n = self.count()?;
                    if n != u32::MAX as usize {
                        self.skip(n * 4)?;
                        self.action()?;
                    }
                }
                if nodes == 1 {
                    self.skip(4)?;
                }
            }
            38 => {
                self.array(8)?;
                self.array(8)?;
                self.skip(12)?;
            }
            41 => {
                self.array(8)?;
                self.skip(8)?;
                self.array(28)?;
                self.array(16)?;
                self.array(8)?;
            }
            42 => {
                self.array(8)?;
                self.skip(4)?;
            }
            43 => {
                self.skip(8)?;
                self.array(20)?;
                self.array(8)?;
                self.array(8)?;
            }
            45 => {
                for _ in 0..4 {
                    self.array(8)?;
                }
                self.array(40)?;
                self.skip(4)?;
            }
            46 => {
                self.array(8)?;
                self.skip(8)?;
                for _ in 0..self.count()? {
                    self.array(4)?;
                    self.action()?;
                }
            }
            47 => {
                self.string()?;
                self.skip(8)?;
            }
            48 => {
                self.skip(16)?;
                self.array(8)?;
            }
            49 => {
                self.skip(8)?;
                self.array(8)?;
                for _ in 0..2 {
                    self.string()?;
                    self.skip(4)?;
                }
            }
            _ => bail!("roadFormat"),
        }
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct Road {
    pub id: u64,
    pub guard: u8,
    pub hidden: bool,
}
pub(super) fn parse(data: &[u8]) -> Result<Vec<Road>> {
    ensure!(
        num(data, 0)? == 907 && wide(data, 4)? == 0x750461 && num(data, 12)? == 3,
        "roadFormat"
    );
    let mut s = Sector(&data[16..]);
    let mut roads = Vec::new();
    let count = s.count()?;
    for _ in 0..count {
        s.item(&mut roads)?;
    }
    s.array(56)?;
    s.array(8)?;
    ensure!(s.0.is_empty(), "roadFormat");
    Ok(roads)
}
