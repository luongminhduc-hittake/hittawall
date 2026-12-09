use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    config::BASE_PATH,
    cs2::{CS2, bvh::read_bvh},
    error::{self, AppError},
    parser::bvh::Bvh,
};

pub mod bvh;

#[derive(Deserialize)]
struct BvhCache {
    build_date: String,
    bvh: Bvh,
}

#[derive(Serialize)]
struct BvhCacheRef<'a> {
    build_date: &'a str,
    bvh: &'a Bvh,
}

pub fn read_map(cs2: &CS2) -> Option<Bvh> {
    let (triangles, materials) = read_bvh(cs2)?;
    let mut bvh = Bvh::new();
    bvh.set(triangles, materials);
    bvh.build();
    Some(bvh)
}

pub fn load_map(map_name: &str, build_date: &str) -> Option<Bvh> {
    if build_date.is_empty() {
        return None;
    }

    let path = cache_path(&maps_dir(), map_name)?;
    let bytes = std::fs::read(path).ok()?;
    let cache: BvhCache = postcard::from_bytes(&bytes).ok()?;
    if cache.build_date != build_date || cache.bvh.surface_materials().len() <= 1 {
        return None;
    }
    Some(cache.bvh)
}

pub fn save_map(map_name: &str, build_date: &str, bvh: &Bvh) {
    if build_date.is_empty() {
        return;
    }

    let dir = maps_dir();
    // the game thread writes this: a read-only config folder must not panic
    if let Err(err) = std::fs::create_dir_all(&dir) {
        error::report(
            AppError::new(
                "bvh_cache_dir",
                "Could not save the map cache",
                "Line of sight checks will stay disabled for this map.",
            )
            .details(format!("{}: {err}", dir.display()))
            .fix(format!("Check that you can write to {}.", dir.display())),
        );
        return;
    }
    let Some(path) = cache_path(&dir, map_name) else {
        return;
    };
    let cache = BvhCacheRef { build_date, bvh };
    let Ok(bytes) = postcard::to_stdvec(&cache) else {
        return;
    };

    let temp_path = path.with_extension("bvh.tmp");
    if std::fs::write(&temp_path, bytes).is_ok() {
        let _ = std::fs::rename(temp_path, path);
    }
}

fn maps_dir() -> PathBuf {
    BASE_PATH.join("bvh")
}

/// `map_name` comes from game memory, so it must not be able to walk out of the
/// cache folder and overwrite a file somewhere else.
fn cache_path(dir: &Path, map_name: &str) -> Option<PathBuf> {
    if map_name.is_empty()
        || map_name.contains('/')
        || map_name.contains('\\')
        || map_name.contains("..")
    {
        utils::warn!("refusing implausible map name {map_name:?}");
        return None;
    }
    let name = map_name.strip_suffix(".vpk").unwrap_or(map_name);
    Some(dir.join(format!("{name}.bvh")))
}

pub fn clear_cache() {
    let dir = maps_dir();
    if !dir.exists() {
        return;
    }
    if let Err(err) = std::fs::remove_dir_all(&dir) {
        error::report(
            AppError::new(
                "bvh_cache_clear",
                "Could not clear the map cache",
                "Old map files are still on disk.",
            )
            .details(format!("{}: {err}", dir.display()))
            .fix(format!("Check that you can write to {}.", dir.display())),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::cache_path;

    fn dir() -> &'static Path {
        Path::new("/tmp/bvh-maps")
    }

    #[test]
    fn a_normal_map_name_stays_inside_the_cache_folder() {
        assert_eq!(
            cache_path(dir(), "de_dust2"),
            Some(dir().join("de_dust2.bvh"))
        );
        assert_eq!(
            cache_path(dir(), "de_dust2.vpk"),
            Some(dir().join("de_dust2.bvh"))
        );
    }

    #[test]
    fn a_map_name_cannot_escape_the_cache_folder() {
        for name in [
            "",
            "..",
            "../hittawall",
            "de/dust2",
            "de\\dust2",
            "a/../../etc/passwd",
        ] {
            assert_eq!(cache_path(dir(), name), None, "{name:?} phai bi tu choi");
        }
    }
}
