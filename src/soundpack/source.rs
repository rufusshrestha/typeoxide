//! Where a soundpack's files come from, and finding packs on disk.
//!
//! A pack can be:
//! - a folder containing `config.json`,
//! - a folder whose single sub-folder contains `config.json` (how many zips extract),
//! - a `.zip` file as downloaded, with `config.json` at the root or in one folder.
//!
//! Audio file names in configs are matched case-insensitively and may use `\`
//! separators or Mechvibes' `#/` root prefix, because many packs were made on Windows.

use super::spec::{self, PackKind};
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

pub enum PackSource {
    Dir(PathBuf),
    Zip { path: PathBuf, root: String },
}

/// A pack found on disk, for menus and lookup by id.
#[derive(Debug, Clone)]
pub struct PackInfo {
    /// Folder or zip name (without `.zip`); what the config file stores.
    pub id: String,
    pub name: String,
    /// `None` for the built-in pack.
    pub path: Option<PathBuf>,
}

const CONFIG: &str = "config.json";

impl PackSource {
    pub fn open(path: &Path) -> Result<Self> {
        if path.is_dir() {
            return find_config_dir(path)
                .map(PackSource::Dir)
                .with_context(|| format!("no {CONFIG} in {}", path.display()));
        }
        if is_zip(path) {
            let mut zip = open_zip(path)?;
            let root = zip_root(&mut zip)
                .with_context(|| format!("no {CONFIG} in {}", path.display()))?;
            return Ok(PackSource::Zip { path: path.to_owned(), root });
        }
        bail!("{} is not a soundpack folder or .zip", path.display())
    }

    pub fn read_config(&self) -> Result<String> {
        let bytes = self.read_file(CONFIG)?;
        // Tolerate a UTF-8 BOM, which some Windows editors add.
        let text = String::from_utf8_lossy(&bytes);
        Ok(text.trim_start_matches('\u{feff}').to_owned())
    }

    pub fn read_file(&self, name: &str) -> Result<Vec<u8>> {
        let rel = normalise(name);
        match self {
            PackSource::Dir(dir) => {
                let path = resolve_case_insensitive(dir, &rel)
                    .with_context(|| format!("{rel} not found in {}", dir.display()))?;
                std::fs::read(&path).with_context(|| format!("reading {}", path.display()))
            }
            PackSource::Zip { path, root } => {
                let mut zip = open_zip(path)?;
                let wanted = format!("{root}{rel}");
                let entry = zip
                    .file_names()
                    .filter_map(|n| n.ok().map(|n| n.into_owned()))
                    .find(|n| n == &wanted)
                    .or_else(|| {
                        zip.file_names()
                            .filter_map(|n| n.ok().map(|n| n.into_owned()))
                            .find(|n| n.eq_ignore_ascii_case(&wanted))
                    })
                    .with_context(|| format!("{rel} not found in {}", path.display()))?;
                let mut file = zip.by_name(&entry)?;
                let mut buf = Vec::with_capacity(file.size() as usize);
                file.read_to_end(&mut buf)?;
                Ok(buf)
            }
        }
    }
}

/// Strip `#/`, `./`, leading `/` and convert `\` to `/`.
pub(crate) fn normalise(name: &str) -> String {
    let mut s = name.trim().replace('\\', "/");
    loop {
        let before = s.len();
        for prefix in ["#/", "./", "/"] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.to_owned();
            }
        }
        if s.len() == before {
            return s;
        }
    }
}

fn resolve_case_insensitive(dir: &Path, rel: &str) -> Option<PathBuf> {
    let exact = dir.join(rel);
    if exact.is_file() {
        return Some(exact);
    }
    let mut cur = dir.to_path_buf();
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        let direct = cur.join(part);
        cur = if direct.exists() {
            direct
        } else {
            std::fs::read_dir(&cur)
                .ok()?
                .flatten()
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))?
                .path()
        };
    }
    cur.is_file().then_some(cur)
}

fn find_config_dir(dir: &Path) -> Option<PathBuf> {
    if dir.join(CONFIG).is_file() {
        return Some(dir.to_owned());
    }
    let mut candidates = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && !is_junk(p) && p.join(CONFIG).is_file());
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

fn is_junk(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n == "__MACOSX" || n.to_string_lossy().starts_with('.'))
}

fn is_zip(p: &Path) -> bool {
    p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

fn open_zip(path: &Path) -> Result<zip::ZipArchive<File>> {
    let f = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    zip::ZipArchive::new(f).with_context(|| format!("reading zip {}", path.display()))
}

/// Folder prefix (with trailing `/`) of the shallowest `config.json` in the zip.
fn zip_root(zip: &mut zip::ZipArchive<File>) -> Option<String> {
    zip.file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .filter(|n| !n.starts_with("__MACOSX/"))
        .filter(|n| {
            let file = n.rsplit('/').next().unwrap_or(n);
            file.eq_ignore_ascii_case(CONFIG)
        })
        .map(|n| n[..n.len() - CONFIG.len()].to_owned())
        .filter(|root| root.matches('/').count() <= 1)
        .min_by_key(|root| root.len())
}

fn pack_id(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match name.len().checked_sub(4) {
        Some(i) if name[i..].eq_ignore_ascii_case(".zip") => name[..i].to_owned(),
        _ => name,
    }
}

/// Describe the pack at `path`, or `None` if it isn't a usable keyboard pack.
pub fn inspect(path: &Path) -> Option<PackInfo> {
    let source = PackSource::open(path).ok()?;
    let spec = match source.read_config().and_then(|t| spec::parse(&t)) {
        Ok(s) => s,
        Err(e) => {
            log::debug!("skipping {}: {e:#}", path.display());
            return None;
        }
    };
    if spec.kind == PackKind::Mouse {
        return None;
    }
    let id = pack_id(path);
    Some(PackInfo { name: spec.name.unwrap_or_else(|| id.clone()), id, path: Some(path.to_owned()) })
}

/// All keyboard packs in `dirs` (earlier directories win on duplicate ids),
/// sorted by display name.
pub fn discover(dirs: &[PathBuf]) -> Vec<PackInfo> {
    let mut out: Vec<PackInfo> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if is_junk(&path) || !(path.is_dir() || is_zip(&path)) {
                continue;
            }
            if let Some(info) = inspect(&path)
                && !out.iter().any(|p| p.id == info.id)
            {
                out.push(info);
            }
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const CFG: &str = r#"{"name":"Zippy","audio_file":"Sound.OGG","definitions":{"KeyA":{"timing":[[0,1]]}}}"#;

    fn write_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut w = zip::ZipWriter::new(File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in files {
            w.start_file(*name, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn normalise_handles_windows_and_mechvibes_prefixes() {
        assert_eq!(normalise("#/sound.ogg"), "sound.ogg");
        assert_eq!(normalise("./sub\\a.wav"), "sub/a.wav");
        assert_eq!(normalise("/a.wav"), "a.wav");
    }

    #[test]
    fn folder_pack_with_case_insensitive_files() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("config.json"), CFG).unwrap();
        std::fs::write(tmp.path().join("sound.ogg"), b"audio").unwrap();
        let src = PackSource::open(tmp.path()).unwrap();
        assert_eq!(src.read_file("Sound.OGG").unwrap(), b"audio");
        assert!(src.read_file("missing.ogg").is_err());
    }

    #[test]
    fn nested_folder_pack_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        let inner = tmp.path().join("Pack");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::create_dir_all(tmp.path().join("__MACOSX")).unwrap();
        std::fs::write(inner.join("config.json"), CFG).unwrap();
        assert!(matches!(PackSource::open(tmp.path()).unwrap(), PackSource::Dir(d) if d == inner));
    }

    #[test]
    fn config_with_bom_is_read() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("config.json"), format!("\u{feff}{CFG}")).unwrap();
        let src = PackSource::open(tmp.path()).unwrap();
        assert!(spec::parse(&src.read_config().unwrap()).is_ok());
    }

    #[test]
    fn zip_pack_root_and_nested() {
        let tmp = tempfile::tempdir().unwrap();
        let flat = tmp.path().join("flat.zip");
        write_zip(&flat, &[("config.json", CFG.as_bytes()), ("sound.ogg", b"A")]);
        assert_eq!(PackSource::open(&flat).unwrap().read_file("Sound.OGG").unwrap(), b"A");

        let nested = tmp.path().join("nested.ZIP");
        write_zip(
            &nested,
            &[
                ("__MACOSX/Pack/config.json", b"junk"),
                ("Pack/config.json", CFG.as_bytes()),
                ("Pack/sound.ogg", b"B"),
            ],
        );
        let src = PackSource::open(&nested).unwrap();
        assert!(matches!(&src, PackSource::Zip { root, .. } if root == "Pack/"));
        assert_eq!(src.read_file("#/sound.ogg").unwrap(), b"B");
    }

    #[test]
    fn discover_lists_keyboard_packs_and_skips_others() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::create_dir_all(d.join("folder-pack")).unwrap();
        std::fs::write(
            d.join("folder-pack/config.json"),
            r#"{"name":"Alpha","audio_file":"a.ogg","definitions":{"KeyA":{"timing":[[0,1]]}}}"#,
        )
        .unwrap();
        write_zip(&d.join("zipped.zip"), &[("config.json", CFG.as_bytes())]);
        std::fs::create_dir_all(d.join("mouse")).unwrap();
        std::fs::write(
            d.join("mouse/config.json"),
            r#"{"soundpack_type":"Mouse","audio_file":"m.ogg","definitions":{"MouseLeft":{"timing":[[0,1]]}}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(d.join("not-a-pack")).unwrap();
        std::fs::write(d.join("readme.txt"), "x").unwrap();

        let packs = discover(&[d.to_owned(), d.join("does-not-exist")]);
        let ids: Vec<_> = packs.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect();
        assert_eq!(ids, vec![("folder-pack", "Alpha"), ("zipped", "Zippy")]);
    }

    #[test]
    fn discover_keeps_first_duplicate() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        for (dir, name) in [(&a, "First"), (&b, "Second")] {
            std::fs::create_dir_all(dir.path().join("same")).unwrap();
            std::fs::write(
                dir.path().join("same/config.json"),
                format!(r#"{{"name":"{name}","audio_file":"a","definitions":{{"KeyA":{{"timing":[[0,1]]}}}}}}"#),
            )
            .unwrap();
        }
        let packs = discover(&[a.path().to_owned(), b.path().to_owned()]);
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].name, "First");
    }
}
