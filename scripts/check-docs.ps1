# Documentation checks: every ADR has a Status line and a Date line; ADR numbers are unique.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$fail = $false
$files = Get-ChildItem docs/adr -Filter "[0-9][0-9][0-9][0-9]-*.md" -ErrorAction SilentlyContinue
foreach ($f in $files) {
  $text = Get-Content $f.FullName -Raw
  if ($text -notmatch "(?m)^Status:") { Write-Host "missing 'Status:' in $($f.Name)"; $fail = $true }
  if ($text -notmatch "(?m)^Date:") { Write-Host "missing 'Date:' in $($f.Name)"; $fail = $true }
}
$dups = $files | ForEach-Object { $_.Name.Substring(0,4) } | Group-Object | Where-Object { $_.Count -gt 1 }
if ($dups) { Write-Host "duplicate ADR numbers"; $fail = $true }
if ($fail) { exit 1 }
