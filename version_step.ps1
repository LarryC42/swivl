# Increments the major or minor version of this project. Run it through major_step.cmd or minor_step.cmd.
#   major: 1.4.2 -> 2.0.0      minor: 1.4.2 -> 1.5.0
# The build number (raised by every build) is a separate counter and is not reset.
param([Parameter(Mandatory = $true)][ValidateSet('major', 'minor')][string]$Part)
$ErrorActionPreference = 'Stop'

# The Cargo project is in this folder or in one folder directly below it.
$manifest = Join-Path $PSScriptRoot 'Cargo.toml'
if (-not (Test-Path -LiteralPath $manifest)) {
    $found = @(Get-ChildItem -LiteralPath $PSScriptRoot -Directory |
        ForEach-Object { Join-Path $_.FullName 'Cargo.toml' } | Where-Object { Test-Path -LiteralPath $_ })
    if ($found.Count -ne 1) { Write-Host "Expected one Cargo.toml below $PSScriptRoot, found $($found.Count)."; exit 1 }
    $manifest = $found[0]
}
Set-Location -LiteralPath (Split-Path $manifest)

$json = cargo metadata --no-deps --offline --format-version 1
if ($LASTEXITCODE -ne 0) { Write-Host 'cargo metadata failed. Nothing was changed.'; exit 1 }
$packages = @(($json -join "`n" | ConvertFrom-Json).packages)

# The project's version: [workspace.package], else the root [package], else the one most crates have.
$old = $null
$section = ''
foreach ($line in [IO.File]::ReadAllLines($manifest)) {
    if ($line -match '^\s*(\[.+\])') { $section = $Matches[1] }
    elseif ($section -in '[workspace.package]', '[package]' -and $line -match '^\s*version\s*=\s*"([^"]+)"') {
        $old = $Matches[1]
        if ($section -eq '[workspace.package]') { break }
    }
}
if (-not $old) { $old = ($packages | Group-Object version | Sort-Object Count -Descending | Select-Object -First 1).Name }
if ($old -notmatch '^(\d+)\.(\d+)\.\d+') { Write-Host "Cannot read the version '$old'. Nothing was changed."; exit 1 }
$new = if ($Part -eq 'major') { "$([int]$Matches[1] + 1).0.0" } else { "$($Matches[1]).$([int]$Matches[2] + 1).0" }

# Crates at the project's version move with it. Crates with another version (vendored code) stay.
$names = @($packages | Where-Object { $_.version -eq $old } | ForEach-Object { $_.name })
$files = @($manifest) + @($packages | ForEach-Object { $_.manifest_path }) |
    ForEach-Object { (Resolve-Path -LiteralPath $_).ProviderPath } | Sort-Object -Unique
$oldPattern = [regex]::Escape($old)
$utf8 = New-Object Text.UTF8Encoding $false
foreach ($file in $files) {
    $text = [IO.File]::ReadAllText($file)
    $section = ''
    $lines = $text -split "`n"
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $line = $lines[$i]
        if ($line -match '^\s*(\[.+\])') { $section = $Matches[1] }
        elseif ($section -in '[workspace.package]', '[package]') {
            $lines[$i] = $line -replace "^(\s*version\s*=\s*`")$oldPattern`"", "`${1}$new`""
        }
        elseif ($line -match '\bpath\s*=' -and $line -match '^\s*"?([\w-]+)"?\s*=') {
            $name = $Matches[1]
            if ($line -match '\bpackage\s*=\s*"([^"]+)"') { $name = $Matches[1] }
            if ($names -contains $name) {
                $lines[$i] = $line -replace "(\bversion\s*=\s*`"[=^~]?)$oldPattern`"", "`${1}$new`""
            }
        }
    }
    $changed = $lines -join "`n"
    if ($changed -cne $text) { [IO.File]::WriteAllText($file, $changed, $utf8) }
}

# Bring the workspace's own entries in Cargo.lock along, so builds with --locked still work.
if (Test-Path -LiteralPath 'Cargo.lock') {
    cargo update --workspace --offline --quiet
    if ($LASTEXITCODE -ne 0) { Write-Host 'Cargo.lock was not updated; the next cargo build will do it.' }
}
Write-Host "Version $old -> $new"
exit 0
