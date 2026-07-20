# Contributing to TPT-SpectrumOS

Thanks for your interest in contributing!

## Workspace conventions

- This is a Cargo workspace with `resolver = "2"`. Shared settings live in the
  root `Cargo.toml` under `[workspace.package]`, `[workspace.dependencies]`, and
  `[workspace.lints]`. Add new dependencies via `[workspace.dependencies]` and
  reference them with `version.workspace = true` etc.
- Format with `cargo fmt` and ensure `cargo fmt --check` is clean.
- Lint with `cargo clippy --workspace --all-targets`; the workspace sets
  `clippy::all = "warn"` and `unsafe_code = "deny"` (carved out only in `dsp`,
  `hal`, `rt`).
- Tests must pass: `cargo test --workspace`.

## Unsafe code

`unsafe` is permitted **only** in the innermost DSP loops of `dsp`, `hal`, and
`rt`. Each `unsafe` block must:
- be wrapped by a safe public API, and
- carry a `// SAFETY:` comment documenting the invariant that makes it sound.

Do not introduce `unsafe` elsewhere without discussing it first.

## Versioning

The crates are **versioned independently** (no lockstep). Each crate declares
its own `version` directly in its local `Cargo.toml` and pins its internal
dependencies with an explicit `version = "..."` (path deps are likewise written
out per crate, not inherited from `[workspace.dependencies]`). This lets a
leaf crate (e.g. `dsp`) bump its semver without forcing a release of every
downstream crate. The shared `[workspace.package]` table deliberately omits a
`version` so it cannot be inherited.

When you change a crate and it warrants a version bump, bump **only that
crate's** `version` and update the `version = "..."` constraints in the
`Cargo.toml` files of the crates that depend on it. Bumping a leaf dependency
does not require bumping dependents unless their public API/contract changed.

The publish order remains leaf-first:
`core` → {`dsp`, `fec`, `fronthaul`, `rt`} → {`phy`, `hal`} → `mac` → facade.
`testkit` stays unpublished (`publish = false`).

## Commit / PR guidelines

- Keep commits focused; write clear, imperative commit messages.
- Update `CHANGELOG.md` (Keep-a-Changelog format) for any user-visible change.
- Add or update tests for new behavior; doc examples (`cargo test --doc`) must
  compile and pass.

## License

By contributing you agree that your contributions are licensed under the dual
MIT OR Apache-2.0 license, matching the rest of the project.
