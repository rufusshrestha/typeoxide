//! Importing and deleting soundpacks.
//!
//! Imports are copied into the typeoxide soundpack folder, so everything in that
//! folder is user-added and survives uninstall. Packs elsewhere (e.g. the Mechvibes
//! app's own folders) are never modified.

use super::source::{PackInfo, PackSource};
use super::{SoundPack, spec};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// Audio formats that can be imported as a single "every key plays this" sound.
pub const AUDIO_EXTENSIONS: &[&str] = &["ogg", "mp3", "wav", "flac"];

fn has_ext(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// True if the pack lives in `user_dir` (and can be deleted).
pub fn is_user_pack(info: &PackInfo, user_dir: &Path) -> bool {
    info.path.as_deref().is_some_and(|p| p.parent() == Some(user_dir))
}

/// Where a listed pack comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The synthesized default sound.
    BuiltIn,
    /// Copied into TypeOxide's folder; can be renamed and deleted.
    Imported,
    /// Found in the Mechvibes app's folders; read-only, can be imported.
    Mechvibes,
    /// Found in a folder listed in `soundpack_dirs`.
    Folder,
}

pub fn origin(info: &PackInfo, user_dir: &Path, mechvibes_dirs: &[PathBuf]) -> Origin {
    let Some(path) = info.path.as_deref() else { return Origin::BuiltIn };
    let parent = path.parent();
    if parent == Some(user_dir) {
        Origin::Imported
    } else if mechvibes_dirs.iter().any(|d| parent == Some(d.as_path())) {
        Origin::Mechvibes
    } else {
        Origin::Folder
    }
}

/// How many of a pack's keys have a release sound: `(with release, total)`.
/// `None` for the built-in sound (all keys) or if the pack can't be read.
pub fn release_coverage(info: &PackInfo) -> Option<(usize, usize)> {
    let source = PackSource::open(info.path.as_deref()?).ok()?;
    let spec = spec::parse(&source.read_config().ok()?).ok()?;
    let with_release = spec.keys.values().filter(|k| k.up.is_some()).count();
    Some((with_release, spec.keys.len()))
}

/// Import a Mechvibes pack (folder or `.zip`) or a single audio file into `dest`.
/// The pack is validated first. Returns the new pack's id.
pub fn import(src: &Path, dest: &Path) -> Result<String> {
    import_with_id(src, dest, None)
}

/// Copy a discovered pack (e.g. from the Mechvibes app) into `dest`, keeping its
/// id when that's free. Because `dest` is searched first, the copy then takes the
/// original's place in the list (with any custom name), and deleting the copy
/// brings the original back.
pub fn import_discovered(info: &PackInfo, dest: &Path) -> Result<String> {
    let src = info.path.as_deref().context("the built-in sound can't be imported")?;
    import_with_id(src, dest, Some(&info.id))
}

fn import_with_id(src: &Path, dest: &Path, preferred: Option<&str>) -> Result<String> {
    std::fs::create_dir_all(dest).with_context(|| format!("creating {}", dest.display()))?;
    if src.is_file() && has_ext(src, AUDIO_EXTENSIONS) {
        return import_audio_file(src, dest);
    }

    let source = PackSource::open(src)?;
    let spec = spec::parse(&source.read_config()?)?;
    if spec.kind == spec::PackKind::Mouse {
        bail!("this is a mouse soundpack; typeoxide plays keyboard packs");
    }
    SoundPack::load(&source, "")?; // fails if nothing is playable

    let stem = file_stem(src);
    let pick_id = |dest: &Path| match preferred {
        Some(id) if is_safe_id(id) && !id_taken(dest, id) => id.to_owned(),
        _ => unique_id(dest, &stem),
    };
    match &source {
        PackSource::Zip { path, .. } => {
            let id = pick_id(dest);
            std::fs::copy(path, dest.join(format!("{id}.zip")))
                .with_context(|| format!("copying {}", path.display()))?;
            Ok(id)
        }
        PackSource::Dir(dir) => {
            let id = pick_id(dest);
            copy_dir(dir, &dest.join(&id))?;
            Ok(id)
        }
    }
}

fn import_audio_file(src: &Path, dest: &Path) -> Result<String> {
    let file_name = src.file_name().context("no file name")?.to_string_lossy().into_owned();
    let stem = file_stem(src); // safe folder name
    let display = file_name.rsplit_once('.').map_or(file_name.as_str(), |(s, _)| s).to_owned();
    let config = serde_json::json!({
        "name": display,
        "config_version": "2",
        "definition_method": "multi",
        "audio_file": file_name,
        // A key with no timing plays the whole file; `key` is the fallback for all keys.
        "definitions": { "key": {} },
    });

    // Validate in a temporary folder inside `dest`, then move into place.
    let staging = dest.join(format!(".import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let result = (|| {
        std::fs::copy(src, staging.join(&file_name))
            .with_context(|| format!("copying {}", src.display()))?;
        std::fs::write(staging.join("config.json"), serde_json::to_string_pretty(&config)?)?;
        SoundPack::load(&PackSource::Dir(staging.clone()), &stem)
            .context("the audio file could not be decoded")?;
        let id = unique_id(dest, &stem);
        std::fs::rename(&staging, dest.join(&id))?;
        Ok(id)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

/// Delete a user-imported pack. Refuses anything outside `user_dir`.
pub fn delete(info: &PackInfo, user_dir: &Path) -> Result<()> {
    if !is_user_pack(info, user_dir) {
        bail!("only imported soundpacks can be deleted");
    }
    let path = info.path.as_deref().expect("checked by is_user_pack");
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
    .with_context(|| format!("deleting {}", path.display()))
}

fn file_stem(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = match name.rsplit_once('.') {
        Some((s, _)) if path.is_file() && !s.is_empty() => s.to_owned(),
        _ => name,
    };
    let clean: String = stem
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { '_' })
        .collect();
    let clean = clean.trim().trim_start_matches('.').to_owned();
    if clean.is_empty() { "soundpack".into() } else { clean }
}

/// A pack id that is safe as a single file name.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\', '\0'])
}

fn id_taken(dest: &Path, id: &str) -> bool {
    dest.join(id).exists() || dest.join(format!("{id}.zip")).exists()
}

/// `stem`, or `stem-2`, `stem-3`, ... so no existing folder or zip is overwritten.
fn unique_id(dest: &Path, stem: &str) -> String {
    let taken = |id: &str| id_taken(dest, id);
    if !taken(stem) {
        return stem.to_owned();
    }
    (2..).map(|n| format!("{stem}-{n}")).find(|id| !taken(id)).expect("unbounded")
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target: PathBuf = to.join(entry.file_name());
        if ty.is_dir() {
            if entry.file_name() != "__MACOSX" {
                copy_dir(&entry.path(), &target)?;
            }
        } else if ty.is_file() {
            std::fs::copy(entry.path(), &target)
                .with_context(|| format!("copying {}", entry.path().display()))?;
        } // symlinks are skipped
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soundpack::source::discover;
    use crate::soundpack::tests::wav;
    use std::fs::File;
    use std::io::Write;

    const CFG: &str =
        r#"{"name":"Clicky","audio_file":"click.wav","definitions":{"KeyA":{"timing":[[0,50]]}}}"#;

    fn pack_dir(root: &Path, name: &str) -> PathBuf {
        let d = root.join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("config.json"), CFG).unwrap();
        std::fs::write(d.join("click.wav"), wav(100)).unwrap();
        d
    }

    #[test]
    fn import_folder_then_delete() {
        let src = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let pack = pack_dir(src.path(), "My Pack");
        let id = import(&pack, dest.path()).unwrap();
        assert_eq!(id, "My Pack");
        assert!(pack.exists(), "source is left alone");

        let found = discover(&[dest.path().to_owned()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Clicky");
        assert!(is_user_pack(&found[0], dest.path()));

        // Second import of the same pack gets a new id instead of overwriting.
        assert_eq!(import(&pack, dest.path()).unwrap(), "My Pack-2");

        delete(&found[0], dest.path()).unwrap();
        assert!(!dest.path().join("My Pack").exists());
    }

    #[test]
    fn import_zip_copies_it() {
        let src = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let zip_path = src.path().join("download.zip");
        let mut w = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        w.start_file("Pack/config.json", opts).unwrap();
        w.write_all(CFG.as_bytes()).unwrap();
        w.start_file("Pack/click.wav", opts).unwrap();
        w.write_all(&wav(100)).unwrap();
        w.finish().unwrap();

        assert_eq!(import(&zip_path, dest.path()).unwrap(), "download");
        assert!(dest.path().join("download.zip").is_file());
    }

    #[test]
    fn import_single_audio_file_makes_every_key_play_it() {
        let src = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let file = src.path().join("thock!.wav");
        std::fs::write(&file, wav(80)).unwrap();
        let id = import(&file, dest.path()).unwrap();
        assert_eq!(id, "thock_");

        let pack =
            SoundPack::load(&PackSource::open(&dest.path().join(&id)).unwrap(), "").unwrap();
        assert_eq!(pack.name, "thock!");
        let a = pack.sound_for("KeyA", 1);
        let space = pack.sound_for("Space", 2);
        assert_eq!(a, space);
        assert_eq!(a.down.end, 80, "whole file plays");
        assert_eq!(std::fs::read_dir(dest.path()).unwrap().count(), 1, "no staging left");
    }

    #[test]
    fn invalid_imports_are_rejected_and_leave_nothing() {
        let src = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let bad_audio = src.path().join("broken.ogg");
        std::fs::write(&bad_audio, b"not audio").unwrap();
        assert!(import(&bad_audio, dest.path()).is_err());

        let not_pack = src.path().join("random");
        std::fs::create_dir_all(&not_pack).unwrap();
        assert!(import(&not_pack, dest.path()).is_err());

        let mouse = src.path().join("mouse");
        std::fs::create_dir_all(&mouse).unwrap();
        std::fs::write(
            mouse.join("config.json"),
            r#"{"soundpack_type":"Mouse","audio_file":"m.wav","definitions":{"MouseLeft":{"timing":[[0,1]]}}}"#,
        )
        .unwrap();
        assert!(import(&mouse, dest.path()).is_err());

        assert_eq!(std::fs::read_dir(dest.path()).unwrap().count(), 0);
    }

    #[test]
    fn importing_a_mechvibes_pack_replaces_it_in_the_list_until_deleted() {
        let mech = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        let original = pack_dir(mech.path(), "mv-1234");
        let dirs = [user.path().to_owned(), mech.path().to_owned()];
        let mech_dirs = [mech.path().to_owned()];

        let found = discover(&dirs);
        assert_eq!(found.len(), 1);
        assert_eq!(origin(&found[0], user.path(), &mech_dirs), Origin::Mechvibes);

        let id = import_discovered(&found[0], user.path()).unwrap();
        assert_eq!(id, "mv-1234", "same id, so selection and custom names carry over");
        let found = discover(&dirs);
        assert_eq!(found.len(), 1, "the copy takes the original's place");
        assert_eq!(origin(&found[0], user.path(), &mech_dirs), Origin::Imported);

        delete(&found[0], user.path()).unwrap();
        assert!(original.join("config.json").exists(), "Mechvibes files untouched");
        let found = discover(&dirs);
        assert_eq!(origin(&found[0], user.path(), &mech_dirs), Origin::Mechvibes, "original is back");
    }

    #[test]
    fn importing_twice_does_not_overwrite() {
        let mech = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        pack_dir(mech.path(), "mv-1");
        let info = &discover(&[mech.path().to_owned()])[0];
        assert_eq!(import_discovered(info, user.path()).unwrap(), "mv-1");
        assert_eq!(import_discovered(info, user.path()).unwrap(), "mv-1-2");
    }

    #[test]
    fn release_coverage_counts_keys_with_release_sounds() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("p");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("config.json"),
            r#"{"audio_file":"a.wav","definitions":{"KeyA":{"timing":[[0,1],[2,3]]},"KeyB":{"timing":[[0,1]]},"KeyC":{"timing":[[0,1]]}}}"#,
        )
        .unwrap();
        let info = PackInfo { id: "p".into(), name: "p".into(), path: Some(d) };
        assert_eq!(release_coverage(&info), Some((1, 3)));
        let builtin = PackInfo { id: "default".into(), name: "d".into(), path: None };
        assert_eq!(release_coverage(&builtin), None);
    }

    #[test]
    fn origins() {
        let user = Path::new("/u");
        let mech = [PathBuf::from("/m")];
        let info = |p: Option<&str>| PackInfo { id: "x".into(), name: "x".into(), path: p.map(PathBuf::from) };
        assert_eq!(origin(&info(None), user, &mech), Origin::BuiltIn);
        assert_eq!(origin(&info(Some("/u/x")), user, &mech), Origin::Imported);
        assert_eq!(origin(&info(Some("/m/x")), user, &mech), Origin::Mechvibes);
        assert_eq!(origin(&info(Some("/other/x")), user, &mech), Origin::Folder);
        assert!(!is_safe_id("../x") && !is_safe_id(".hidden") && !is_safe_id("") && is_safe_id("mv-12 ab"));
    }

    #[test]
    fn packs_outside_the_user_folder_cannot_be_deleted() {
        let other = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        let pack = pack_dir(other.path(), "mechvibes-pack");
        let info = PackInfo { id: "x".into(), name: "x".into(), path: Some(pack.clone()) };
        assert!(delete(&info, user.path()).is_err());
        assert!(pack.exists());
        let builtin = PackInfo { id: "default".into(), name: "d".into(), path: None };
        assert!(delete(&builtin, user.path()).is_err());
    }
}
