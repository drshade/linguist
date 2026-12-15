# Agent notes for linguist

Rust library (+ optional CLI) for programming language detection, vendoring
definitions from upstream [github-linguist](https://github.com/github-linguist/linguist).
Process docs (syncing, releasing) live in [MAINTAINING.md](MAINTAINING.md).

**Contributing a change?** Read [CONTRIBUTING.md](CONTRIBUTING.md) first —
it determines whether your change even belongs in this repo.

## Building and testing

```bash
bash tests/pull-samples.sh   # REQUIRED once per clone, before cargo test
cargo test                   # library
cargo test --workspace       # library, CLI and generator
```

- **The samples suite silently self-skips if `tests/samples/` is missing**
  (it's gitignored). A green `cargo test` on a fresh clone proves nothing
  until you have run `tests/pull-samples.sh` — it fetches the fixtures
  matching the commit pinned in `definitions/UPSTREAM_COMMIT`.
- Run the binary with `cargo run -p linguist-cli -- <paths>`.
- CI checks formatting, Clippy and tests across the workspace, plus a
  build on the MSRV declared in the workspace manifest.
- Regenerate `src/generated.rs` with `cargo run -p linguist-codegen`
  after pulling definitions or changing the generator.

## Vendored files — do not hand-edit

`definitions/*.yml` (`languages.yml`, `heuristics.yml`, `vendor.yml` and the
other data files) and `UPSTREAM_COMMIT` are verbatim snapshots of a single upstream commit,
refreshed by `definitions/pull-new.sh` (run weekly by the sync workflow).
Hand edits will be silently overwritten by the next sync.

- A heuristic regex `fancy-regex` can't compile is fixed upstream, never
  patched locally (see MAINTAINING.md).
- Definitions and samples must come from the same upstream commit — always
  re-run `tests/pull-samples.sh` after `pull-new.sh`.

## Mutation responsibility stays with the human

Agents are welcome — encouraged — to write and maintain code here: edit
files, run tests, refactor, prepare everything. But actions that mutate
shared or published state belong to the human owning the work, because they
carry the accountability for them:

- `git commit`, `git push`, creating or deleting branches and tags
- merging/accepting PRs (including Dependabot and sync-workflow PRs)
- publishing (`cargo publish`) or anything else that leaves the machine

Work to a finished, verified state in the working tree, then report what's
ready and suggest commit boundaries — and stop there. If you're assisting a
contributor, the same rule applies in their fork: your human reviews, owns
the commits, and opens the PR. Repository automation may merge upstream sync PRs and
compatible Dependabot updates after the checks in CI pass. This exception
applies only to those workflows.

## Workspace and releases

`linguist` and `linguist-cli` share a version. `linguist-codegen` is private.
Merging a version bump to main *is* a release: once both CI jobs pass, the
Release workflow tags `vX.Y.Z`, publishes to
crates.io and creates the GitHub Release. The weekly sync PR already
includes the patch version bump. Never bump versions or tag on your own
initiative — the maintainer decides releases. `main` rejects direct pushes:
every change, the maintainer's included, lands through a PR. See
MAINTAINING.md.
