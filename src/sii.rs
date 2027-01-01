use crate::{
    backup::{digest, read},
    detector::Format,
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{HashMap, HashSet},
    fs,
    ops::Range,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
#[derive(Debug, thiserror::Error)]
#[error("SII • line {0}")]
struct ParseError(usize);
#[derive(Debug)]
pub struct Field {
    pub key: Range<usize>,
    pub value: Range<usize>,
}
#[derive(Debug)]
pub struct Unit {
    pub(crate) span: Range<usize>,
    pub kind: String,
    pub id: String,
    pub fields: Vec<Field>,
}
#[derive(Debug)]
pub struct Document {
    raw: String,
    pub units: Vec<Unit>,
    index: HashMap<String, usize>,
}
impl Document {
    pub fn find_unit(&self, id: &str) -> Option<&Unit> {
        self.index.get(id).map(|&i| &self.units[i])
    }
    pub fn typed<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Unit> {
        self.units.iter().filter(move |u| u.kind == kind)
    }
    pub fn one(&self, kind: &str) -> Option<&Unit> {
        let mut it = self.units.iter().filter(|u| u.kind == kind);
        let u = it.next()?;
        it.next().is_none().then_some(u)
    }
    pub fn values<'a>(&'a self, u: &'a Unit) -> impl Iterator<Item = (&'a str, &'a str)> {
        u.fields
            .iter()
            .map(|f| (&self.raw[f.key.clone()], &self.raw[f.value.clone()]))
    }
    pub fn find_field<'a>(&'a self, u: &'a Unit, k: &str) -> Option<&'a str> {
        self.values(u).find(|(key, _)| *key == k).map(|(_, v)| v)
    }
    pub fn array<'a>(&'a self, u: &'a Unit, k: &str) -> Result<Vec<&'a str>> {
        let count = self.find_field(u, k).context("array")?.parse::<usize>()?;
        ensure!(count <= u.fields.len(), "array count");
        let prefix = format!("{k}[");
        let mut a = Vec::with_capacity(count);
        for (key, v) in self.values(u) {
            if let Some(i) = key.strip_prefix(&prefix) {
                ensure!(
                    i.strip_suffix(']').context("index")?.parse::<usize>()? == a.len(),
                    "array index"
                );
                a.push(v)
            }
        }
        ensure!(count == a.len(), "array length");
        Ok(a)
    }
    pub fn references(&self) -> HashMap<&str, Vec<(&str, &str)>> {
        let mut map = HashMap::<&str, Vec<_>>::new();
        for u in &self.units {
            for (k, v) in self.values(u) {
                if v.starts_with("_nameless.") || self.index.contains_key(v) {
                    map.entry(v).or_default().push((u.id.as_str(), k))
                }
            }
        }
        map
    }
    pub fn serialize_sii(&self) -> &[u8] {
        self.raw.as_bytes()
    }
    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.raw.into_bytes()
    }
    pub fn set_fields(&self, changes: &[(&str, &str, &str, &str)]) -> Result<Vec<u8>> {
        self.edit(changes, &[])
    }
    // Counts are ordinary scalar edits. Insert only complete indexed lines, then
    // check both the original prefix and new suffix against the reparsed file.
    pub(crate) fn edit(
        &self,
        changes: &[(&str, &str, &str, &str)],
        arrays: &[(&Unit, &str, Vec<&str>)],
    ) -> Result<Vec<u8>> {
        Ok(self.edit_with_units(changes, arrays, "", 0)?.into_bytes())
    }
    pub(crate) fn edit_with_units(
        &self,
        changes: &[(&str, &str, &str, &str)],
        arrays: &[(&Unit, &str, Vec<&str>)],
        units: &str,
        added: usize,
    ) -> Result<Self> {
        use std::fmt::Write;
        let mut edits = Vec::new();
        if !units.is_empty() {
            let last = self.units.last().context("unit")?.span.end;
            let pos = last + self.raw[last..].find('\n').context("unit")? + 1;
            edits.push((pos..pos, units));
        }
        let mut inserts = Vec::new();
        for (u, key, extra) in arrays {
            let count = self.array(u, key)?.len();
            let last = if count == 0 {
                key.to_string()
            } else {
                format!("{key}[{}]", count - 1)
            };
            let f = u
                .fields
                .iter()
                .find(|f| self.raw[f.key.clone()] == last)
                .context("array index")?;
            let start = self.raw[..f.key.start].rfind('\n').context("array")? + 1;
            let indent = &self.raw[start..f.key.start];
            let end = f.value.end + self.raw[f.value.end..].find('\n').context("array")? + 1;
            let line = &self.raw[f.value.end..end];
            let eol = &line[line.trim_end_matches(['\r', '\n']).len()..];
            let mut insert = String::new();
            for (n, value) in extra.iter().enumerate() {
                ensure!(token(value), "array");
                write!(insert, "{indent}{key}[{}]: {value}{eol}", count + n)?;
            }
            inserts.push((end, insert));
        }
        for (pos, text) in &inserts {
            edits.push((*pos..*pos, text.as_str()));
        }
        for &(id, key, old, new) in changes {
            let u = self.find_unit(id).context("unit")?;
            let f = u
                .fields
                .iter()
                .find(|f| &self.raw[f.key.clone()] == key)
                .context("field")?;
            ensure!(
                &self.raw[f.value.clone()] == old && !new.contains(['\r', '\n']),
                "field mismatch"
            );
            edits.push((f.value.clone(), new));
        }
        edits.sort_by_key(|(r, _)| r.start);
        let mut cursor = 0;
        let mut text = String::with_capacity(self.raw.len());
        for (r, v) in edits {
            ensure!(cursor <= r.start, "duplicate edit");
            text.push_str(&self.raw[cursor..r.start]);
            text.push_str(v);
            cursor = r.end
        }
        text.push_str(&self.raw[cursor..]);
        ensure!(text.len() <= 128 * 1024 * 1024, "128 MiB");
        let verified = parse_sii(text)?;
        ensure!(
            verified.units.len() == self.units.len() + added,
            "unit count"
        );
        for (u, key, extra) in arrays {
            let before = self.array(u, key)?;
            let after = verified.array(verified.find_unit(&u.id).context("unit")?, key)?;
            ensure!(
                after.strip_prefix(before.as_slice()) == Some(extra.as_slice()),
                "round trip"
            );
        }
        for &(id, key, _, new) in changes {
            ensure!(
                verified
                    .find_unit(id)
                    .and_then(|u| verified.find_field(u, key))
                    == Some(new),
                "round trip"
            );
        }
        Ok(verified)
    }
}
fn clean(s: &str) -> Option<&str> {
    let mut quoted = false;
    let mut escape = false;
    for (i, b) in s.bytes().enumerate() {
        if escape {
            escape = false
        } else if quoted && b == b'\\' {
            escape = true
        } else if b == b'"' {
            quoted = !quoted
        } else if !quoted && (b == b'#' || b == b'/' && s.as_bytes().get(i + 1) == Some(&b'/')) {
            return Some(s[..i].trim());
        }
    }
    (!quoted).then_some(s.trim())
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
pub fn parse_sii(raw: String) -> Result<Document> {
    ensure!(!raw.contains('\0'), "NUL");
    let mut units = Vec::new();
    let mut index = HashMap::new();
    let mut current: Option<Unit> = None;
    let mut keys = HashSet::new();
    let mut stage = 0;
    let mut fields = 0;
    let span = |s: &str| {
        let i = s.as_ptr() as usize - raw.as_ptr() as usize;
        i..i + s.len()
    };
    for (n, line) in raw.split('\n').enumerate() {
        let err = || ParseError(n + 1);
        let s = clean(if n == 0 {
            line.trim_start_matches('\u{feff}')
        } else {
            line
        })
        .ok_or_else(err)?;
        if s.is_empty() {
            continue;
        }
        if stage == 0 {
            let tail = s.strip_prefix("SiiNunit").ok_or_else(err)?.trim();
            stage = match tail {
                "" => 1,
                "{" => 2,
                _ => return Err(err().into()),
            };
            continue;
        }
        if stage == 1 {
            ensure!(s == "{", err());
            stage = 2;
            continue;
        }
        ensure!(stage == 2, err());
        if s == "}" {
            if let Some(mut u) = current.take() {
                u.span.end = span(s).end;
                units.push(u);
                keys.clear()
            } else {
                stage = 3
            }
            continue;
        }
        let (a, b) = s.split_once(':').ok_or_else(err)?;
        let key = a.trim();
        let value = b.trim();
        if let Some(u) = &mut current {
            let valid = token(key)
                || key.split_once('[').is_some_and(|(k, x)| {
                    token(k)
                        && x.strip_suffix(']')
                            .is_some_and(|i| i.bytes().all(|b| b.is_ascii_digit()))
                });
            ensure!(
                valid
                    && !value.is_empty()
                    && (value.starts_with('"') || !value.contains(['{', '}']))
                    && (key.ends_with("[]") || keys.insert(key)),
                err()
            );
            fields += 1;
            ensure!(fields <= 3_000_000, err());
            u.fields.push(Field {
                key: span(key),
                value: span(value),
            });
        } else {
            let id = value.strip_suffix('{').ok_or_else(err)?.trim();
            ensure!(
                token(key)
                    && token(id)
                    && index.insert(id.to_owned(), units.len()).is_none()
                    && units.len() < 300000,
                err()
            );
            current = Some(Unit {
                span: span(s),
                kind: key.to_owned(),
                id: id.to_owned(),
                fields: Vec::new(),
            })
        }
    }
    ensure!(stage == 3 && !units.is_empty(), "SII • EOF");
    Ok(Document { raw, units, index })
}
pub struct Decoded {
    pub doc: Document,
    pub hash: String,
    pub format: Format,
    pub path: PathBuf,
}
pub struct TextFile {
    pub text: String,
    pub hash: String,
    pub format: Format,
}

// The standalone reader does not require an editor schema or a sibling info.sii.
pub fn read_text(path: &Path) -> Result<TextFile> {
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("sii")),
        "extension"
    );
    let mut bytes = read(path)?;
    let hash = digest(&bytes);
    let format = Format::detect(&bytes);
    tracing::info!(?format, "read SII");
    ensure!(format != Format::Unknown, "Unknown format");
    if format != Format::Text {
        bytes = convert_copy(&bytes)?;
    }
    let text = String::from_utf8(bytes).context("invalidText")?;
    let body = text.trim_start_matches('\u{feff}').trim_start();
    ensure!(
        !text.contains('\0')
            && body
                .strip_prefix("SiiNunit")
                .is_some_and(|s| s.trim_start().starts_with('{'))
            && body.contains('}'),
        "invalidText"
    );
    Ok(TextFile { text, hash, format })
}

pub fn export_copy(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("sii") || ext.eq_ignore_ascii_case("txt"))
            && path
                .file_name()
                .is_some_and(|n| !n.to_string_lossy().contains(':')),
        "exportType"
    );
    ensure!(!path.try_exists()?, "copyExists");
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().context("exportType")?)?;
    temp.write_all(text.as_bytes())?;
    temp.as_file().sync_all()?;
    ensure!(read(temp.path())? == text.as_bytes(), "invalidText");
    temp.persist_noclobber(path)?;
    Ok(())
}

pub fn decrypt_file(path: &Path) -> Result<Decoded> {
    let TextFile { text, hash, format } = read_text(path)?;
    let doc = parse_sii(text).inspect_err(|_| tracing::error!("parser"))?;
    Ok(Decoded {
        doc,
        hash,
        format,
        path: path.into(),
    })
}

const DECODER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/SII_Decrypt.exe"));

fn stage_decoder(exe: &Path) -> Result<fs::File> {
    use std::io::{Read, Write};
    fs::File::create_new(exe)
        .and_then(|mut file| file.write_all(DECODER))
        .context("decoderStart")?;
    // Keep Windows from replacing or writing the checked image until it starts.
    let lock = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(exe)
        .context("decoderStart")?;
    let mut staged = Vec::with_capacity(DECODER.len());
    (&lock)
        .take(DECODER.len() as u64 + 1)
        .read_to_end(&mut staged)
        .context("decoderIntegrity")?;
    ensure!(
        digest(&staged) == env!("SII_DECODER_SHA256"),
        "decoderIntegrity"
    );
    Ok(lock)
}

fn convert_copy(bytes: &[u8]) -> Result<Vec<u8>> {
    let temp = tempfile::Builder::new()
        .prefix("tss-sii-")
        .tempdir()
        .context("decoderStart")?;
    let exe = std::path::absolute(temp.path().join("SII_Decrypt.exe"))?;
    let lock = stage_decoder(&exe)?;
    let input = temp.path().join("input.sii");
    fs::write(&input, bytes)?;
    let output = temp.path().join("output.sii");
    let stdout = temp.path().join("out");
    let stderr = temp.path().join("err");
    tracing::info!("built-in SII_Decrypt");
    let mut child = Command::new(exe)
        .args(["input.sii", "output.sii"])
        .current_dir(temp.path())
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(fs::File::create(&stdout)?)
        .stderr(fs::File::create(&stderr)?)
        .spawn()
        .context("decoderStart")?;
    drop(lock);
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(45)
            || fs::metadata(&output).is_ok_and(|m| m.len() > crate::backup::LIMIT)
            || [&stdout, &stderr]
                .iter()
                .any(|p| fs::metadata(p).is_ok_and(|m| m.len() > 1 << 20))
        {
            child.kill()?;
            child.wait()?;
            bail!("SII_Decrypt.exe • timeout / output limit")
        }
        std::thread::sleep(Duration::from_millis(50))
    };
    let out = read(&stdout)?;
    let err = read(&stderr)?;
    ensure!(
        status.success()
            && err.trim_ascii().is_empty()
            && !String::from_utf8_lossy(&out)
                .to_lowercase()
                .contains("error:"),
        "SII_Decrypt.exe • {status} • stderr {} B",
        err.len()
    );
    let bytes = read(&output).context("decoderFailed")?;
    ensure!(
        Format::detect(&bytes) == Format::Text,
        "SII_Decrypt.exe • SiiNunit"
    );
    temp.close()?;
    Ok(bytes)
}
