# Contributing to Shortcnt

Shortcnt targets Windows 11 x64. Use the toolchain and Windows SDK described in the [build guide](README.md#build). Keep search logic in the portable library and Windows integration under `src/windows`.

## Code layout

| Area | Responsibility |
| --- | --- |
| `src/calculator.rs`, `catalog.rs`, `search.rs` | Evaluate expressions, index files and rank results. Keep these modules independent of GPUI and Win32. |
| `src/engine.rs`, `settings.rs` | Apply background search updates and manage local profiles. |
| `src/windows/mod.rs`, `worker.rs` | Coordinate panel state, background indexing, queries and icon loading. Keep blocking work off the rendering path. |
| `src/windows/interaction.rs`, `rows.rs`, `view.rs` | Handle keyboard input and settings, prepare localized rows and render the cards. |
| `src/windows/native.rs`, `placement.rs`, `shell.rs` | Manage the window, taskbar position, hotkey, tray and Windows Shell actions. |
| `src/windows/hairline.rs`, `papirus.rs` | Render interface symbols and resolve application and file icons. |

Keep module-specific tests alongside the Rust code. Use `tests/` for end-to-end search scenarios, performance checks and package tests. Include a regression test with a bug fix when practical.

## Brand assets

The [Shortcnt artwork](assets/brand/) includes full logos and standalone keycaps. Use the gradient by default and the `mono` variants for single-color surfaces. Choose `dark` for a dark background and `light` for a light background. Keep the keycap interior transparent.

The launcher embeds both SVG logos. Windows uses `shortcnt.ico` for dark surfaces and `shortcnt-light.ico` for light ones. When changing the keycap, export both icons at 16, 20, 24, 32, 40, 48, 64, 96, 128 and 256 px. The installer uses a 164 × 314 px welcome image and a 150 × 57 px header in `assets/`.

## Branches and commits

1. Start a short-lived branch from current `main`. Use a descriptive name such as `feat/calculator-history`, `fix/hotkey-conflict` or `perf/search-allocations`.
2. Make small [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). For example, `perf(search): share parent directories across results`.
3. Open a pull request targeting `main`. Explain the change, how you tested it and any user-visible limitations. Include before and after measurements for performance work.
4. Use a conventional title for the squash commit. CI accepts `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `ci`, `chore`, `build`, `style` and `revert`, with an optional scope and breaking-change marker.
5. Wait for the audit and Windows checks. Review the diff, squash merge, then remove the merged branch. Branch protection is optional for this personal project.

## Local checks

```powershell
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release --all-targets
```

Commit `Cargo.lock` with dependency changes. For compiler upgrades, update `rust-toolchain.toml` and run the same checks. CI caches dependencies and runs `cargo audit` on pushes, pull requests and weekly. Investigate warnings and fix known vulnerabilities before releasing. To run the audit locally, install `cargo-audit` with `cargo install cargo-audit --locked`.

Pin GitHub Actions to full commit hashes and record their release versions in comments. Windows CI verifies the portable archive and exercises installation, migration, reinstallation and removal on a disposable runner. Run the installer test only in a clean Windows profile because it writes to the Start menu and registry.

## Performance checks

```powershell
cargo test --locked --release --test search --test performance -- --ignored --test-threads=1 --nocapture
```

CI measures the 95th percentile of the matching loop. The 10,000-file case allows 50 ms. The 100,000-file stress case allows 100 ms both with and without saved choices. The latter discards five warm-up queries and measures the next 50. These budgets catch large regressions on shared runners. Measure the [full Windows application](docs/guia.md#validación-en-windows) separately.

## Releases

1. Update the version in `Cargo.toml`, refresh the package entry in `Cargo.lock` with `cargo check` and write the release notes in [CHANGELOG.md](CHANGELOG.md).
2. Merge the tested pull request. Tag the resulting commit on `main` with `v` followed by the exact package version. Push the tag to `origin`. Never move a published version tag.
3. The Windows workflow builds and tests the installer, ZIP and removal process. **Publish Shortcnt** verifies the tag against the tested commit and uploads both artifacts plus `SHA256SUMS.txt`. Versions ending in `-alpha.N`, `-beta.N` or `-rc.N` are prereleases. Plain `X.Y.Z` versions are stable releases.
4. Check the published hashes and verify the [manual Windows scenarios](docs/guia.md#pruebas-funcionales) on a desktop before recommending the build for daily use.
