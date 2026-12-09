use std::path::{Path, PathBuf};

use crate::error::{self, AppError};

pub fn load<T: Default>(
    kind: &str,
    path: &Path,
    parse: impl FnOnce(&str) -> Result<T, String>,
) -> T {
    if !path.exists() || path.is_dir() {
        return T::default();
    }

    let read_id = format!("read:{}", path.display());
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            error::report(
                AppError::new(
                    read_id,
                    format!("Could not read {kind}"),
                    format!("Could not read {kind}. Defaults are in use."),
                )
                .details(format!("{}: {err}", path.display()))
                .fix("Check the file permissions with `ls -l`.")
                .fix(
                    "If the file was created while running as root, change its owner with `chown`.",
                )
                .fix("Make sure the file is valid UTF-8 text."),
            );
            return T::default();
        }
    };
    error::resolve(&read_id);

    let invalid_id = format!("invalid:{}", path.display());
    match parse(&text) {
        Ok(value) => {
            error::resolve(&invalid_id);
            value
        }
        Err(reason) => {
            report_invalid(kind, path, &reason, invalid_id);
            T::default()
        }
    }
}

fn report_invalid(kind: &str, path: &Path, reason: &str, id: String) {
    let outcome = match backup_invalid(path) {
        Ok(backup) => format!(
            "The invalid file was moved to {} and defaults are in use instead.",
            backup.display()
        ),
        Err(err) => format!(
            "A backup could not be made ({err}), so the file may be overwritten.\nDefaults are in use instead."
        ),
    };
    error::report(
        AppError::new(
            id,
            format!("Invalid {kind}"),
            format!("Could not parse {kind}. Defaults are in use."),
        )
        .details(format!("{}:\n{reason}\n\n{outcome}", path.display())),
    );
}

fn backup_invalid(path: &Path) -> std::io::Result<PathBuf> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // never replace an earlier backup when invalid files recur
    let mut backup = path.with_file_name(format!("{name}.bak"));
    let mut index = 1;
    while backup.exists() {
        backup = path.with_file_name(format!("{name}.bak.{index}"));
        index += 1;
    }
    std::fs::rename(path, &backup)?;
    Ok(backup)
}

pub fn store(kind: &str, path: &Path, contents: Result<String, String>) {
    let serialize_id = format!("serialize:{kind}");
    let contents = match contents {
        Ok(contents) => contents,
        Err(reason) => {
            error::report(
                AppError::new(
                    serialize_id,
                    format!("Could not save {kind}"),
                    format!("Could not serialize {kind}."),
                )
                .details(reason)
                .fix("This is a bug in hittawall. Please report it, including hittawall.log."),
            );
            return;
        }
    };
    error::resolve(&serialize_id);

    let write_id = format!("write:{}", path.display());
    match write_atomically(path, &contents) {
        Ok(()) => error::resolve(&write_id),
        Err(err) => {
            let folder = path.parent().unwrap_or(path).display();
            error::report(
                AppError::new(
                    write_id,
                    format!("Could not save {kind}"),
                    format!("Could not save {kind}. Changes may be lost on restart."),
                )
                .details(format!("{}: {err}", path.display()))
                .fix(format!("Check that you can write to {folder}."))
                .fix("Check that the disk has free space with `df -h`.")
                .fix("If the folder was created while running as root, change its owner with `chown`."),
            );
        }
    }
}

/// Write next to the target and rename over it: a crash leaves either the old or
/// the new file, never half of one.
fn write_atomically(path: &Path, contents: &str) -> std::io::Result<()> {
    // same folder as the target: rename across filesystems fails with EXDEV
    let tmp = path.with_extension(format!("toml.tmp.{}", std::process::id()));
    std::fs::write(&tmp, contents)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = std::fs::remove_file(&tmp);
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::store;

    /// one directory per file name: the two tests run in parallel threads
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hittawall-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("must create the scratch folder");
        dir.join(name)
    }

    // "killed mid-write leaves a whole file" cannot be unit-tested: there is no
    // way to interrupt at exactly the right moment. The two contracts below are
    // the whole testable part.

    #[test]
    fn store_replaces_the_file_and_leaves_no_tmp() {
        let path = scratch("profile.toml");
        store("config", &path, Ok("a = 1\n".to_owned()));
        store("config", &path, Ok("a = 2\n".to_owned()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 2\n");

        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "leftover temp files: {leftovers:?}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn store_leaves_the_old_file_alone_when_serializing_fails() {
        let path = scratch("kept.toml");
        store("config", &path, Ok("a = 1\n".to_owned()));
        store("config", &path, Err("bang".to_owned()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 1\n");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
