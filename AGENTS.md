# clawmark — Agent Context

This file is the entry point for AI agents working on this codebase.

## Communication

Be concise. Answer the question directly; skip preamble, long tables, and repeated summaries unless the user asks for depth.

## Project

`clawmark` is a local Rust CLI that benchmarks two or more `CLAUDE.md` variants against SWE-bench Lite. See [CLAUDE.md](./CLAUDE.md) for project-level coding guidelines.

## Roadmap and plan

The **roadmap / status single source of truth** (shipped features, priority order, backburner) is a maintainer-local file referenced from `AGENTS.local.md`. Read it before starting new feature work, and keep it current when you ship or reprioritize.

`PLAN.md` is the committed v1 design spec (architecture, types, security rules, original phased milestones) — treat it as rationale, not live status; several of its phases have shipped. The committed `README.md`, `docs/*`, and per-module doc comments describe what currently ships and are the source of truth for contributors.

## Priorities

**Minimize dependencies.** Before adding any crate, ask: can this be done with std? If a dep saves fewer than ~50 lines of non-trivial code, use std instead. Every new dependency must be justified in PLAN.md's dependency rationale table before it is added to `Cargo.toml`.

**No scope creep.** Implement exactly what the current roadmap item calls for — nothing more. Do not add flags, config fields, abstractions, or error variants that aren't required by the item's deliverables. If something seems like a natural extension, add it to the roadmap's backburner or note it in a comment/TODO, but do not implement it.

**Protect the minimal core.** The CLI is `doctor`, `run` (two-variant `--a`/`--b` form or N-variant `--variant <label>=<path>` form, with `--model`/`--model-a`/`--model-b`, `--agent`/`--agent-a`/`--agent-b`, `--timeout-secs`, `--out`, `--parallel N`), and `report --out <dir> [--show-patches]` for local SWE-bench Lite comparison. Do not add repeated trials, pass@k, McNemar/Wilson statistics, resume/retry systems, plugin APIs, cloud/remote execution, progress UI, `clawmark.toml`, release automation, or aggregate cost caps unless the roadmap is intentionally expanded first. Per-variant time, token, and cost REPORTING is in scope; budget enforcement, per-task cost caps, and whole-run accounting beyond reporting remain out of scope.

**Keep the variant model simple.** Variants are label-keyed; the two-variant form uses `A`/`B` as labels. Output is written under `--out` as `variants.json`, `run_records.jsonl`, `predictions/<label>.jsonl`, and `harness/<label>.json` — do not reintroduce per-variant `a.jsonl`/`b.jsonl` filenames. Avoid generic benchmark abstractions until there is a second benchmark target.

**Ship the smoke runner first.** If only one thing can work, it must be the reliable bundled 5-task A/B smoke runner. Do not add partial support for all 300 SWE-bench Lite tasks in v1.

**Use the fixed smoke set.** v1 runs exactly `astropy__astropy-12907`, `astropy__astropy-14182`, `astropy__astropy-14365`, `astropy__astropy-14995`, and `astropy__astropy-6938`, in that order. `data/swebench_lite_v1_subset.jsonl` must contain exactly those five unique IDs.

**CLI-only v1.** Require run parameters on the CLI. Do not add `clawmark.toml`, config-file parsing, or the `toml` crate.

**Prefer fewer dependencies over richer internals.** Use plain error messages and empty patches for unresolved outputs. Do not add `anyhow`, `thiserror`, or model-output diff extraction in v1. `tokio` is used for concurrent Claude invocations when `--parallel > 1`; harness invocations remain serial (`std::process::Command`).

**Keep output semantics simple.** `run --out <dir>` must fail if `<dir>` already exists; do not append, clear, resume, or partially reuse previous output. `report --out <dir>` only reads existing v1 output.

**Parse harness results narrowly.** `report` reads `<out>/harness/<label>.json` for each variant and treats their `resolved_ids` arrays as the only source of truth. Do not parse alternate SWE-bench output schemas unless the roadmap changes.

## CI — run before pushing or creating a PR

CI (`.github/workflows/ci.yml`) gates every PR and is stricter than a plain `cargo test`. Run the same commands locally and get them green before pushing:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
cargo build --release --locked
```

Notes:

- `cargo fmt --check` is the first CI step; a single unformatted line fails the whole job. Run `cargo fmt` after editing.
- Clippy runs with `-D warnings` at the crate's `pedantic` level, across all targets and features — default-build clean is not enough.
- A separate job builds with the MSRV pinned in `Cargo.toml` (`rust-version`); avoid features newer than that toolchain.

## Quick orientation

- Language: Rust (edition 2021)
- Benchmark: SWE-bench Lite only (v1)
- Task set: bundled 5-task smoke subset only, fixed to the IDs listed in PLAN.md
- Variants: two or more label-keyed local files; the two-variant form labels them A and B, the N-variant form uses `--variant <label>=<path>`
- Agent backend: `claude` (default) or `cursor` (`cursor-agent`), selectable per variant via `--agent`/`--agent-a`/`--agent-b` or `--variant-agent`
- Execution: up to `--parallel N` agent invocations concurrently within each variant pass (default N=1, sequential); harness always runs serially, one invocation per variant
- Reporting: variants ranked by resolve rate (tie-broken on cost-per-resolve), plus resolved counts and win/tie/both-failed metrics; per-variant wall-clock time (seconds), input tokens, output tokens, and estimated USD cost (shown as `n/a` when the agent CLI did not provide it — always for Cursor); `--show-patches` displays each task's patch truncated to 20 lines; failure summary printed automatically when any task is unresolved
- Claude invocation: `claude -p --output-format json --dangerously-skip-permissions --model <model> --add-dir <workspace> -- <problem_statement>` (note: `--bare` is intentionally NOT used; see the comment in `src/runner.rs`). Variants may use different models via `--model-a`/`--model-b` or `--variant-model`; each defaults to `--model` when the per-variant override is absent.
- Docker: required (SWE-bench harness uses per-instance containers)
- No shell strings in subprocesses — always `Command` argv arrays (harness) or tokio `Command` (agent, when parallel)
- Empty `git diff HEAD` means unresolved; write an empty patch
- Failure records need only `error: Option<String>`, not typed categories
- Variant paths must canonicalize inside the current working directory and A/B must be different files
- `unsafe_code = "forbid"` enforced via `[lints.rust]`
