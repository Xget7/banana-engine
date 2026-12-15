# From one bug report to a verified change

Start from the reported behavior and define one observable success condition.
Read [the quality principles](quality.md) and the relevant domain notes before changing code.

1. Check `git status --short`, `git remote -v`, the starting commit and the active branch.
   Protect other sessions' edits.
   Run `npm run check` and the relevant baseline tests.
   Record pre-existing failures and missing fixtures separately.
2. Turn the report into a deterministic regression test.
   Use the same fixture, setup, input and assertion before and after the change.
   For a web bug, follow the [browser evidence guide](contributing/evidence.md).
3. Record the actual failure and save its output.
   Make the smallest change that restores the contract in the owning layer.
   Repeat the same test and record the result.
   Keep videos and private data under ignored `out/`.
   Never publish a private place, credential, user recording or private model as evidence.
4. Check the diff and rerun `npm run check` and affected suites.
   Choose the [tests for the affected domain](contributing/testing.md).
   Verify any flaky result against the starting revision under the same conditions.
5. Follow the [review and merge procedure](contributing/review.md), including the local-only path when there is no forge.
