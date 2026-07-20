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

For `v0.1.0` the crates are published in lockstep (`version = "0.1.0"`). After
the first release we will decide (see TODO.md M10) whether crates continue in
lockstep or diverge. The publish order is leaf-first:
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
