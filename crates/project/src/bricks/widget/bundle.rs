use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use sha2::{Digest as _, Sha256};

use super::Widget;

pub(crate) struct Bundle {
    pub hash: String,
    pub wasm: Option<String>,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Bundle {
    pub(crate) fn load(widget: &Widget) -> Result<Self> {
        ensure!(
            !widget.bundle_dir.as_os_str().is_empty(),
            "bundle_dir is empty"
        );
        let root = widget.bundle_dir.canonicalize().with_context(|| {
            format!("cannot resolve bundle_dir {}", widget.bundle_dir.display())
        })?;
        ensure!(root.is_dir(), "bundle_dir must be a directory");
        let mut files = BTreeMap::new();
        walk(&root, &root, "", &mut Vec::new(), &mut files)
            .with_context(|| format!("cannot read bundle_dir {}", widget.bundle_dir.display()))?;
        for (field, path) in [
            ("entry", Some(&widget.entry)),
            ("wasm", widget.wasm.as_ref()),
        ] {
            if let Some(path) = path {
                ensure!(safe_path(path), "unsafe {field} path: {path}");
                ensure!(
                    files.contains_key(path),
                    "{field} is not a file in bundle_dir: {path}"
                );
            }
        }
        if let Some(limit) = widget.max_wasm_kb {
            let bytes: u128 = files
                .iter()
                .filter(|(path, _)| {
                    widget
                        .wasm
                        .as_ref()
                        .map_or_else(|| path.ends_with(".wasm"), |wasm| wasm == *path)
                })
                .map(|(_, bytes)| bytes.len() as u128)
                .sum();
            ensure!(
                bytes <= u128::from(limit) * 1024,
                "WASM size {bytes} bytes exceeds max_wasm_kb ({limit} KiB)"
            );
        }
        let wasm = widget.wasm.clone().or_else(|| detect_wasm(&files));

        let mut hasher = Sha256::new();
        for (path, bytes) in &files {
            hasher.update((path.len() as u64).to_be_bytes());
            hasher.update(path.as_bytes());
            hasher.update((bytes.len() as u64).to_be_bytes());
            hasher.update(bytes);
        }
        let mut hash = String::with_capacity(16);
        for byte in &hasher.finalize()[..8] {
            write!(hash, "{byte:02x}").expect("writing to a String is infallible");
        }
        Ok(Self { hash, wasm, files })
    }
}

fn detect_wasm(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let unique = |suffix: &str| {
        let mut paths = files
            .keys()
            .filter(|path| !path.contains('/') && path.ends_with(suffix));
        let first = paths.next()?;
        paths.next().is_none().then(|| first.clone())
    };
    unique("_bg.wasm").or_else(|| unique(".wasm"))
}

fn safe_path(path: &str) -> bool {
    !path.contains('\\')
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
        && !Path::new(path).is_absolute()
}

fn walk(
    root: &Path,
    source: &Path,
    relative: &str,
    ancestors: &mut Vec<PathBuf>,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let metadata =
        fs::symlink_metadata(source).with_context(|| format!("cannot inspect {relative:?}"))?;
    if metadata.is_symlink() {
        let target = source
            .canonicalize()
            .with_context(|| format!("broken or cyclic symlink at {relative:?}"))?;
        ensure!(
            target.starts_with(root),
            "symlink at {relative:?} escapes bundle_dir"
        );
        return walk(root, &target, relative, ancestors, files);
    }
    if metadata.is_dir() {
        ensure!(
            !ancestors.iter().any(|path| path == source),
            "cyclic directory at {relative:?}"
        );
        ancestors.push(source.to_path_buf());
        let mut entries = fs::read_dir(source)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_cached_key(fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name();
            let name = name.to_str().context("bundle path is not UTF-8")?;
            ensure!(safe_path(name), "unsafe bundle path: {name:?}");
            let child = if relative.is_empty() {
                name.to_owned()
            } else {
                format!("{relative}/{name}")
            };
            walk(root, &entry.path(), &child, ancestors, files)?;
        }
        ancestors.pop();
    } else if metadata.is_file() {
        files.insert(
            relative.to_owned(),
            fs::read(source).with_context(|| format!("cannot read {relative:?}"))?,
        );
    } else {
        bail!("bundle entry {relative:?} is not a regular file or directory");
    }
    Ok(())
}
