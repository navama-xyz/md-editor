//! The app version (FR-28, D-047). It is set when compiling with a version
//! tag, `MD_EDITOR_VERSION=v0.2.0 cargo build --release` (scripts/build-packages.sh
//! passes its argument the same way); without one it is Cargo.toml's version.

/// The tag given at compile time, or Cargo.toml's version.
const RAW: &str = match option_env!("MD_EDITOR_VERSION") {
    Some(tag) if !tag.is_empty() => tag,
    _ => env!("CARGO_PKG_VERSION"),
};

/// The version to show, e.g. "0.2.0" (a tag's leading "v" is dropped).
pub fn version() -> &'static str {
    normalize(RAW)
}

fn normalize(tag: &str) -> &str {
    let tag = tag.trim();
    tag.strip_prefix('v').or_else(|| tag.strip_prefix('V')).unwrap_or(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_the_tags_v() {
        assert_eq!(normalize("v0.2.0"), "0.2.0");
        assert_eq!(normalize("V1.0.0"), "1.0.0");
        assert_eq!(normalize(" 0.3.1 "), "0.3.1");
        assert_eq!(normalize("0.1.0"), "0.1.0");
    }

    #[test]
    fn has_a_version() {
        assert!(!version().is_empty());
        assert!(!version().starts_with('v'));
    }
}
