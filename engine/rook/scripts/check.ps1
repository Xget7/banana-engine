# The gate every change must pass: formatting, clippy (warnings are errors),
# tests, and cargo-deny's bans (`cargo install cargo-deny`).
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Tests that draw text need Roblox's fonts: fetch them into Rook's data
# folder as the player does (with no network, what is there answers),
# and fail those tests instead of skipping them if there are none
# (crates/rook-gui/src/tests.rs).
cargo xtask content rbxasset://fonts/families/SourceSansPro.json > $null
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$env:ROOK_TEST_FONTS = "required"
cargo test --workspace
$tests = $LASTEXITCODE
Remove-Item Env:ROOK_TEST_FONTS
if ($tests -ne 0) { exit $tests }
# Only the allowed crates depend on winit, cpal, ureq and rayon (deny.toml).
cargo deny check bans
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Code drift (copied functions, long comment blocks, environment reads
# below rook-engine), docs drift (links, indexes, Studio check dates, the
# roadmap's marks) (apps/xtask/src/commands/drift.rs).
cargo xtask drift
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# A file's topics decide when it's split, not its length (see CONTRIBUTING);
# very long ones are pointed out as worth a look. Comments and blank lines
# don't count.
git ls-files '*.rs' '*.wgsl' '*.luau' | ForEach-Object {
    $code = (Get-Content $_ | Where-Object { $_ -match '\S' -and $_ -notmatch '^\s*(//|--)' }).Count
    if ($code -gt 1000) { Write-Warning "$_ has $code lines of code; check it still covers one topic" }
}
Write-Host "check passed"
