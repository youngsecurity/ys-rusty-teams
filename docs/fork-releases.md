# Fork releases

This fork (`youngsecurity/ys-rusty-teams`) ships its own builds. A fork release is an upstream release plus the fork's changes.

## Version

| Item | Rule |
|---|---|
| Tag | `vX.Y.Z+ys.N`: the upstream release it is built on, then the fork's counter for that release, starting at 1 |
| Workspace version | `X.Y.Z+ys.N` in `Cargo.toml`, set by the release commit `chore(release): X.Y.Z+ys.N` |
| Tag object | Annotated and signed, message `Rusty Teams X.Y.Z+ys.N` |
| Branch | `release/X.Y.Z`, cut from the upstream tag `vX.Y.Z`. `main` follows upstream's `main` and is not released from |

## What a fork build does differently

| Area | Upstream build | Fork build |
|---|---|---|
| Updates | Checks upstream's GitHub releases and swaps itself | Never updates itself (`updates_disabled` in `crates/ui/base/src/updater.rs`). The feed is upstream's, so an update would replace the fork build with an upstream one |
| Update signature | Built with upstream's public key | Built without a key |
| Platforms | Linux, Windows x64 and ARM64, macOS | Windows x64 |
| Windows file version | `X.Y.Z.0` | `X.Y.Z.0`, the `+ys.N` part shows in the product version text |

## Cut a release

| Step | What |
|---|---|
| 1 | `git switch -c release/X.Y.Z vX.Y.Z` (or switch to the branch when it exists) |
| 2 | Cherry-pick the fork's changes from `main`, oldest first |
| 3 | Set `version` in `Cargo.toml` to `X.Y.Z+ys.N`, run `cargo update --workspace`, commit as `chore(release): X.Y.Z+ys.N` |
| 4 | Run the Test workflow by hand on the branch and wait for Linux and Windows |
| 5 | `git tag -s vX.Y.Z+ys.N -m "Rusty Teams X.Y.Z+ys.N"`, push the branch and the tag |
| 6 | The Fork release workflow (`.github/workflows/ys-release.yml`) builds the exe and publishes the GitHub release with `SHA256SUMS` |

## Workflows on the fork

| Workflow | State | Why |
|---|---|---|
| Fork release | On | Builds and publishes `+ys` tags |
| Build | Switched off in the fork's Actions settings | It runs for every tag, builds every platform, publishes its own release and pushes a Homebrew cask commit to `main` |
| Nightly, Flake, Flake update, Stale PRs | Off | GitHub switches scheduled workflows off on a fork |
