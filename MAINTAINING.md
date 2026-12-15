# Maintaining

How to keep this crate in sync with upstream [github-linguist](https://github.com/github-linguist/linguist), and how releases work.

## Upstream data sources

This crate vendors two sets of files from upstream, pinned to a single upstream commit:

| What | Location | Pulled by |
|------|----------|-----------|
| Language/heuristic/vendor definitions | `definitions/*.yml` | `definitions/pull-new.sh` |
| Detection test fixtures | `tests/samples/` | `tests/pull-samples.sh` |

**They are always a matched pair.** `pull-new.sh` snapshots upstream HEAD and records its commit SHA in `definitions/UPSTREAM_COMMIT`; `pull-samples.sh` fetches the samples from exactly that commit. This keeps the samples test deterministic: the samples always correspond to the committed definitions, no matter when they are fetched. (Upstream changes language names, sample categorisation, and definitions in the same commits, so mixing snapshots causes spurious failures.)

`tests/samples/` is gitignored — it is re-fetched locally and never committed; run `tests/pull-samples.sh` after cloning to get the samples matching the committed `UPSTREAM_COMMIT`.

## Updating definitions

Normally automated: the **Sync upstream definitions** workflow (`.github/workflows/sync-upstream.yml`) runs weekly (and on manual dispatch), pulls both sources, runs the tests, and opens a PR if the definitions changed. When tests pass, the PR also includes a patch version bump, so merging it leaves main release-ready — publishing is then just tagging (the PR body contains the exact commands). GitHub does not fire `pull_request` workflows for PRs opened with the built-in `GITHUB_TOKEN`, so the sync workflow explicitly dispatches `ci.yml` on its branch afterwards (`workflow_dispatch` is exempt from that rule); the checks then appear on the PR as usual. If they are ever missing, close/reopen the PR or push to its branch.

Dependabot PRs (dependency bumps) carry no version bump — merge them to main and they ride along in whatever release comes next.

Manually, it is:

```bash
bash definitions/pull-new.sh
cargo run --locked -p linguist-codegen
bash tests/pull-samples.sh
cargo test --workspace
```

Commit `src/generated.rs` alongside the changed files in `definitions/`. The unpublished `linguist-codegen` workspace tool reads the three YAML files and emits Rust tables in a stable order. Run it again after changing the generator or the definition schema. CI regenerates the file and checks for differences. Library builds use the checked-in tables directly.

### If a heuristic regex fails to compile after a pull

Upstream heuristics are used verbatim — there is no local patching. Upstream's own CI checks every heuristic pattern for portability across the Ruby, Go and Rust regex engines (`script/check-regex-compatibility` in github-linguist), so a pattern `fancy-regex` cannot compile should be rare. If one slips through, `tests/definitions_compile.rs` fails and names the offending rule (it compiles every heuristic and vendor pattern eagerly — at runtime the library compiles heuristics lazily, so without it a bad pattern would only surface as a `LinguistError::InvalidRegex` for files of that extension). Fix it upstream (as was done for the Adblock, Rez and Smarty patterns) rather than working around it here.

## Expected `tests/samples` failures after an upstream pull

When the suite fails after a pull, it is almost always one of these upstream changes — not a bug in the Rust code. Detection is usually correct; the *expectation* (derived from the sample's folder name) is what drifted.

- **Extension recategorised** — e.g. `.service` moved from `desktop` to `INI`. The paired samples pull fixes it (upstream moves the sample file to the new language's folder).
- **Language renamed** — e.g. `robots.txt` → `Robots Exclusion Rules` (same `language_id`). The paired samples pull fixes it (upstream renames the folder).
- **Sample folder differs from the language name** — the samples test uses `fs_name` in `languages.yml` to map folders such as `Fstar` to `F*`. Check that the folder matches the upstream `fs_name`.

A genuine bug looks different: a sample whose folder name is unchanged upstream starts detecting as the wrong language. Investigate those against the definition and heuristic logic.

## CI

`.github/workflows/ci.yml` runs on PRs, pushes to main, and `workflow_dispatch` (used by the sync workflow, see above):

- CI checks deterministic regeneration, formatting, Clippy and tests across the workspace.
- The MSRV job reads the library's inherited `rust-version` via Cargo metadata.

Dependabot (`.github/dependabot.yml`) opens weekly PRs for cargo and GitHub Actions updates.

## Branch protection

`main` is governed by the `protect-main` ruleset (GitHub → Settings → Rules → Rulesets; it lives in repository settings, not in this tree). It requires every change to arrive via a pull request (zero approvals — the maintainer can't approve their own PR), and blocks force-pushes and deletion. There are no bypass actors: the escape hatch is temporarily disabling the ruleset, which is deliberate friction.

Besides keeping history reviewable, the PR requirement is what makes the generated release notes complete: GitHub builds them from merged PRs, so a commit pushed straight to main would never be listed.

Required status checks are **not** enabled yet: they would block the weekly sync PR unless the `workflow_dispatch` trick above reliably produces the CI checks on it. Once that has held up over a few sync runs, add `Test, clippy, fmt (stable)` and `MSRV (rust-version in Cargo.toml)` as required checks to the ruleset.

## Releasing

The library and CLI inherit `version` from `[workspace.package]` in the root manifest.
The generator is private. The former `linguist-types` crate is retired.

**Merging a version bump releases both crates.** The weekly sync bumps the shared
patch version. For a manual release, edit the shared version and run
`cargo update --workspace` to refresh the lockfile. When changing the minor
version, also check the library requirement in `linguist-cli/Cargo.toml`.

Before merging, test the workspace and verify both packages together with
`cargo package --locked -p linguist -p linguist-cli`. The registry token must
allow publishing both crates, including creating the CLI crate on its first release.

Once CI passes on main, Auto-release tags the commit if needed and dispatches
Release. Cargo publishes the library first so the CLI can resolve it. If the
library published and the CLI failed, verify the registry state and retry only
the missing package from the release tag. The GitHub Release uses generated notes.

Manual fallback: pushing a `vX.Y.Z` tag by hand still triggers Release directly, and Release can be re-run from the Actions tab by dispatching it with the tag as the ref. If a bad release ships, `cargo yank --version X.Y.Z` withdraws it from new resolutions (yanking never deletes), then bump and merge a fix.
