use std::sync::OnceLock;

static BUILD_VERSION: OnceLock<&'static str> = OnceLock::new();

pub fn set_build_version(version: &'static str) {
    let _ = BUILD_VERSION.set(version);
}

pub fn build_version() -> &'static str {
    BUILD_VERSION.get().copied().unwrap_or("unknown")
}

static RELEASE_TAG: OnceLock<&'static str> = OnceLock::new();

pub fn set_release_tag(tag: &'static str) {
    let _ = RELEASE_TAG.set(tag);
}

/// Set only in builds of a `v*` tag, so local and deployed dev builds never pull a GitHub release.
pub fn release_tag() -> Option<&'static str> {
    RELEASE_TAG.get().copied()
}

/// The release this build counts as: its tag in CI builds (a nightly included), the
/// workspace version (kept equal to the latest release) in a local build.
pub fn running_release() -> &'static str {
    release_tag().unwrap_or(concat!("v", env!("CARGO_PKG_VERSION")))
}

/// SemVer build metadata marks a release of the fork: `v0.12.0+ys.1`.
pub fn is_fork_release(tag: &str) -> bool {
    tag.contains('+')
}

/// Whether this build is a release of the fork. Only a CI build of such a tag is one.
pub fn is_fork_build() -> bool {
    release_tag().is_some_and(is_fork_release)
}

/// The licenses of the third-party code in this release, which every release carries as a file.
pub fn third_party_notice_url() -> String {
    notice_url(running_release())
}

/// A fork release carries its file on the fork. Its `+` is `%2B` in the path of the tag, and the
/// file name has `-` in its place.
fn notice_url(tag: &str) -> String {
    let version = tag.trim_start_matches('v');
    if is_fork_release(tag) {
        let tag = tag.replace('+', "%2B");
        let version = version.replace('+', "-");
        return format!(
            "https://github.com/youngsecurity/ys-rusty-teams/releases/download/{tag}/rusty-teams-{version}-THIRD_PARTY_LICENSES.txt"
        );
    }
    format!(
        "https://github.com/danieldaeschle/rusty-teams/releases/download/{tag}/rusty-teams-{version}-THIRD_PARTY_LICENSES.txt"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_tag_with_build_metadata_is_a_fork_release() {
        assert!(is_fork_release("v0.12.0+ys.1"));
        assert!(!is_fork_release("v0.12.0"));
        assert!(!is_fork_release("v0.13.0-nightly.202612240859"));
    }

    #[test]
    fn the_notice_of_a_fork_release_is_on_the_fork() {
        assert_eq!(
            notice_url("v0.12.0"),
            "https://github.com/danieldaeschle/rusty-teams/releases/download/v0.12.0/rusty-teams-0.12.0-THIRD_PARTY_LICENSES.txt"
        );
        assert_eq!(
            notice_url("v0.12.0+ys.1"),
            "https://github.com/youngsecurity/ys-rusty-teams/releases/download/v0.12.0%2Bys.1/rusty-teams-0.12.0-ys.1-THIRD_PARTY_LICENSES.txt"
        );
    }
}
