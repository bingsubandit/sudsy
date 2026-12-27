# Known bugs

Open bugs only, one row each; the commit that fixes a bug deletes its row. Priority: **P0** changes meaning (any option, default or not) or aborts a whole run with default options; **P1** refuses, crashes on or is unstable on real-world code, or aborts with a non-default option; **P2** a wrong finding, a narrow refusal, or a row marked **Decision first** (the lead decides before a fix); **P3** tests, tooling, performance. First-use numbers refer to [first-use.md](first-use.md), whose evidence files are under `$CARGO_TARGET_DIR/firstuse/evidence/<repo>/` of the sweep host.

| Priority | Area    | Bug                                                                            | Smallest input / evidence                                     | Next step                                                             |
| -------- | ------- | ------------------------------------------------------------------------------ | ------------------------------------------------------------- | --------------------------------------------------------------------- |
| P2       | C/C++   | Macro bodies keep the author's line breaks inside a statement (about 30 files) | `linux-kfifo.c`: `(\` newline `(data)[...] =`                 | A payload mode of `directive-payload-layout` that drops source breaks |
| P3       | Parity  | Lint legs red: coverage floors fallen (nightly-triage.md rows 3, 15)           | `scripts/parity.sh stylecop` 57, `OrderMembersKind.cs`        | Classify into `differences.yaml` or fix the rules                     |
| P3       | Tooling | `finish.sh --all` on a clean tree fails the bench job with exit 2              | Not reproduced; no exit-2 path on a clean tree in the scripts | Run once on a clean tree and read `gh run view ID --log-failed`       |
