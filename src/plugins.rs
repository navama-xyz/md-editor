//! Installed plugins (RD v0.7 FR-38 to FR-41): the plugin folder, and
//! installing, listing and removing plugin files. Each plugin is one `.so`,
//! checked and described by `egui_plugin` without loading it; it is loaded
//! only when its feature is used (the MCP plugin with `--mcp`).

use std::path::{Path, PathBuf};

use egui_plugin::Info;

/// The feature the MCP plugin provides (FR-42).
pub const MCP_FEATURE: &str = "mcp";

/// `$XDG_DATA_HOME/md-editor/plugins`, or `~/.local/share/md-editor/plugins`.
pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("md-editor").join("plugins"))
}

/// An installed plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub info: Info,
    pub path: PathBuf,
}

/// The usable plugins in `dir`, by name. Files that aren't usable plugins
/// are left out.
pub fn list(dir: &Path) -> Vec<Installed> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Installed> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "so"))
        .filter_map(|path| Some(Installed { info: egui_plugin::info::read_file(&path).ok()?, path }))
        .collect();
    out.sort_by_key(|p| p.info.name.to_lowercase());
    out
}

/// The installed plugin that provides `feature`, if any.
pub fn for_feature(dir: &Path, feature: &str) -> Option<Installed> {
    list(dir).into_iter().find(|p| p.info.feature == feature)
}

/// Where a plugin with this id is installed: `<dir>/<id>.so`, so installing
/// a plugin again (a newer version) replaces it.
fn target(dir: &Path, info: &Info) -> PathBuf {
    dir.join(format!("{}.so", info.id))
}

/// The plugin already installed under this one's id, if any.
pub fn installed_as(dir: &Path, info: &Info) -> Option<Installed> {
    let path = target(dir, info);
    egui_plugin::info::read_file(&path).ok().map(|info| Installed { info, path })
}

/// Installs a plugin file checked with `egui_plugin::info::read_file`: copies
/// it into the plugin folder (FR-39). Written to a temporary name first, so a
/// failed copy never leaves a broken plugin.
pub fn install(dir: &Path, file: &Path, info: &Info) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let target = target(dir, info);
    let partial = dir.join(format!(".{}.so.partial", info.id));
    std::fs::copy(file, &partial)?;
    std::fs::rename(&partial, &target).inspect_err(|_| {
        let _ = std::fs::remove_file(&partial);
    })?;
    Ok(target)
}

/// Removes an installed plugin's file (FR-39).
pub fn remove(plugin: &Installed) -> std::io::Result<()> {
    std::fs::remove_file(&plugin.path)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The test plugin (examples/test_plugin.rs), built by `cargo test`:
    /// target/<profile>/examples/libtest_plugin.so, found by walking up
    /// from the test executable.
    pub fn test_plugin() -> PathBuf {
        std::env::current_exe()
            .unwrap()
            .ancestors()
            .map(|dir| dir.join("examples").join("libtest_plugin.so"))
            .find(|p| p.exists())
            .expect("examples/libtest_plugin.so (built by cargo test)")
    }

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("md-editor-plugins-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn install_list_and_remove() {
        let dir = temp_dir();
        assert!(list(&dir).is_empty(), "no folder yet: nothing installed");
        let file = test_plugin();
        let info = egui_plugin::info::read_file(&file).unwrap();
        assert_eq!((info.id.as_str(), info.feature.as_str()), ("test", "test"));
        assert_eq!(installed_as(&dir, &info), None);

        let path = install(&dir, &file, &info).unwrap();
        assert_eq!(path, dir.join("test.so"));
        let listed = list(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].info, info);
        assert_eq!(for_feature(&dir, "test").map(|p| p.path), Some(path.clone()));
        assert_eq!(for_feature(&dir, MCP_FEATURE), None);

        // Installing again replaces it; files that aren't plugins are ignored.
        install(&dir, &file, &info).unwrap();
        std::fs::write(dir.join("junk.so"), b"not a plugin").unwrap();
        assert_eq!(list(&dir).len(), 1);
        assert!(installed_as(&dir, &info).is_some());

        remove(&listed[0]).unwrap();
        assert!(list(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_not_a_plugin_is_refused_with_the_reason() {
        let dir = temp_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("notes.so");
        std::fs::write(&file, b"# just Markdown").unwrap();
        let err = egui_plugin::info::read_file(&file).unwrap_err();
        assert_eq!(err.to_string(), "This file is not a plugin (not a shared library).");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
