# Daily quality review

Run `npm run audit:quality` at the repository root.
It reads tracked and untracked first-party sources in the working tree and writes only the ignored report at `out/quality/grades.json`.
The console lists up to ten findings, starting with broken dependencies.
The report includes all file locations and the change in finding count since the previous scan in this checkout.
A positive change means more findings.
A new checkout starts its own baseline.

## What gets graded

Architecture violations in the web host, editor or engine fail the audit and give that domain an F.
The [architecture checker](../../scripts/quality/architecture.mjs) owns the source list and dependency checks.
Two additional checks review production JavaScript and TypeScript modules.

- The boundary check flags immediate field reads, destructuring, iteration, spreading and type assertions on `JSON.parse` or zero-argument `.json()` results.
  It does not track data through variables or infer the behavior of decoders.
- The duplicate check compares named helpers with simple parameters and bodies of 30 to 1,200 characters.
  It compares syntax tokens across files, ignoring comments, formatting and simple parameter renames.
  Each later copy in file order points to the first matching file.
  Review captured variables and call sites before consolidating.

Direct JSON probes fail the audit, commit and turn checks.
Duplicate candidates are advisory because the same syntax can serve separate contracts.
A means zero findings, B means one, C means two or three and D means four or more.
Grades cover these checks only.
Run `npm run check` and the relevant application tests to verify behavior.

## One cleanup per run

1. Check the working tree and existing pull requests before choosing work.
   Leave other sessions' edits alone.
2. Run the audit and inspect the relevant code.
   Fix broken dependencies first, then unsafe input handling, then repeated logic.
   Skip a suggestion when the contract is already safe or a shared abstraction would obscure ownership.
3. Take one independently testable change.
   Run the focused regression test, `npm run check` and the audit again.
   Record the grade change and evidence in the task result.
4. Follow the [review procedure](review.md) for an isolated fix.
   When there is no actionable change, finish without a commit.
