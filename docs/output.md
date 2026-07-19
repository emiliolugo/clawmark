# Output

```text
out/
  variants.json       # manifest (label, path, hash, model, agent)
  run_records.jsonl   # per task attempt
  predictions/        # harness inputs
  harness/            # harness results
  report.json
  .status             # key=value summary: winner and per-variant resolved counts
```

## `.status` file

Written after a successful run. Format: `winner=<label>; <label1>_resolved=N; ...` followed by a newline. Pairs are separated by `"; "` and follow leaderboard order (highest resolve rate first, tie-broken on cost-per-resolve then label alphabetically).

Example:
```
winner=a; a_resolved=4; b_resolved=2
```

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Validation error (bad flags, invalid variant files, output dir already exists) |
| 2 | Run failed (agent invocation phase failed) |
| 3 | Harness failure (SWE-bench harness invocation or result-parsing failed) |
