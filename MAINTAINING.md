# Maintaining

How to keep this crate in sync with upstream [github-linguist](https://github.com/github-linguist/linguist), and how releases work.

## Upstream data sources

This crate vendors two sets of files from upstream, pinned to a single upstream commit:

| What | Location | Pulled by |
|------|----------|-----------|
| Language/heuristic/vendor definitions and other data files | `definitions/*.yml` | `definitions/pull-new.sh` |
| Detection test fixtures | `tests/samples/` | `tests/pull-samples.sh` |

**They are always a matched pair.** `pull-new.sh` snapshots upstream HEAD and records its commit SHA in `definitions/UPSTREAM_COMMIT`; `pull-samples.sh` fetches the samples from exactly that commit. This keeps the samples test deterministic: the samples always correspond to the committed definitions, no matter when they are fetched. (Upstream changes language names, sample categorisation, and definitions in the same commits, so mixing snapshots causes spurious failures.)

`tests/samples/` is gitignored — it is re-fetched locally and never committed; run `tests/pull-samples.sh` after cloning to get the samples matching the committed `UPSTREAM_COMMIT`.

## Updating definitions

**Sync upstream definitions** runs weekly or on manual dispatch. If any of the three YAML files change, it regenerates the tables and tests them against samples from the same commit. A successful run opens or updates a PR with a shared patch bump. If only upstream HEAD moves, the existing pin stays in place.

The sync dispatches CI on the PR branch. Once stable and MSRV pass, CI squash-merges the exact bot commit if it is one commit ahead of main and only changes the expected files. If main has moved, rerun **Sync upstream definitions** on main to refresh the PR.

GitHub [holds the bot's pull request workflow for approval and suppresses push runs for bot merges](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow). The approval banner can be ignored. CI explicitly dispatches a second run on main after the merge. Release waits for both checks on the merged commit.

Manually, it is:

```bash
bash definitions/pull-new.sh
cargo run --locked -p linguist-codegen
bash tests/pull-samples.sh
cargo test --workspace
```

Commit `src/generated.rs` alongside the changed files in `definitions/`. The unpublished `linguist-codegen` workspace tool reads the YAML files and emits Rust tables in a stable order. Run it again after changing the generator or the definition schema. CI regenerates the file and checks for differences. Library builds use the checked-in tables directly.

To vendor another upstream data file, add it to the list in `pull-new.sh` and re-fetch the current snapshot rather than upstream HEAD, so every file still comes from the commit in `UPSTREAM_COMMIT`:

```bash
bash definitions/pull-new.sh "$(cat definitions/UPSTREAM_COMMIT)"
```

The existing files come back unchanged; commit the new one as the script wrote it.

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

Dependabot checks Cargo and GitHub Actions weekly. CI verifies the bot commit and squash-merges a single-commit PR after stable and MSRV pass if every update is a compatible patch or minor bump. For [Cargo](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html), changing the minor version of a 0.x crate or updating a 0.0.x crate needs review. Major updates, prereleases and unknown versions also stay manual. Actions tracked by major tag already follow that major's minor and patch releases.

Dependency updates ship with the next release. They do not bump the workspace version or dispatch a release.

## Branch protection

The `protect-main` ruleset requires a PR with zero approvals and blocks force pushes and deletion. Administrators can bypass the ruleset. Prefer PRs so the generated release notes include each change.

Check both stable and MSRV results before merging. The ruleset currently allows a merge without those checks. Automatic releases require both jobs to pass on main.

## Releasing

The library and CLI inherit `version` from `[workspace.package]` in the root manifest.
The generator is private. The former `linguist-types` crate is retired.

**Merging a version bump releases both crates.** The weekly sync bumps the shared
patch version. For a manual release, edit the shared version and run
`cargo update --workspace` to refresh the lockfile. When changing the minor
version, also check the library requirement in `linguist-cli/Cargo.toml`.

Before merging, test the workspace and verify both packages together with
`cargo package --locked -p linguist -p linguist-cli`. The registry token must
allow updates to both `linguist` and `linguist-cli`.

When the version has no tag, CI calls the Release workflow after both jobs
pass on main. Release checks both crate versions and tags the tested commit.
Cargo publishes the library first so the CLI can resolve it. If the
library published and the CLI failed, verify the registry state and retry only
the missing package from the release tag. The GitHub Release uses generated notes.

Pushing a `vX.Y.Z` tag or dispatching Release on a tag runs the workspace tests before publishing. If automatic publishing fails after tagging, check crates.io first. If neither crate was published, run `gh workflow run release.yml --ref vX.Y.Z` for that tag. If both were published and only the GitHub Release is missing, use `gh release create vX.Y.Z --verify-tag --generate-notes`.

If a bad release ships, use `cargo yank --version X.Y.Z` for each affected crate to withdraw it from new resolutions, then bump and merge a fix.
