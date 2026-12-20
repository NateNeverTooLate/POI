<#
.SYNOPSIS
  Sets the POI version everywhere it must match before a release.
.EXAMPLE
  .\scripts\bump-version.ps1 -Version 0.8.2
  Then commit, and run the "Build POI (Windows installer)" workflow with tag v0.8.2.
  Installed copies of POI compare their own version with the newest release tag in
  this repository, so every release needs a higher version than the one before it.
#>
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot

function Edit([string]$path, [scriptblock]$change) {
    $full = Join-Path $repo $path
    $text = [IO.File]::ReadAllText($full)
    $new = & $change $text
    if ($new -ceq $text) { Write-Warning "No change in $path" }
    [IO.File]::WriteAllText($full, $new, (New-Object Text.UTF8Encoding($false)))
}

Edit 'launcher/src-tauri/Cargo.toml' { param($t) [regex]::Replace($t, '(?m)^version = "[^"]+"', "version = `"$Version`"", 1) }
Edit 'apps/larp/Cargo.toml'          { param($t) [regex]::Replace($t, '(?m)^version = "[^"]+"', "version = `"$Version`"", 1) }
Edit 'launcher/src-tauri/tauri.conf.json' { param($t) [regex]::Replace($t, '"version":\s*"[^"]+"', "`"version`": `"$Version`"", 1) }
Edit 'launcher/package.json'         { param($t) [regex]::Replace($t, '"version":\s*"[^"]+"', "`"version`": `"$Version`"", 1) }
Edit 'Cargo.lock' { param($t) [regex]::Replace($t, '(?m)(name = "larp"\r?\nversion = )"[^"]+"', "`$1`"$Version`"") }
if (Test-Path (Join-Path $repo 'launcher/src-tauri/Cargo.lock')) {
    Edit 'launcher/src-tauri/Cargo.lock' { param($t) [regex]::Replace($t, '(?m)(name = "larp-launcher"\r?\nversion = )"[^"]+"', "`$1`"$Version`"") }
}
Edit 'CHANGELOG.md' { param($t) "# Changelog`n`n## $Version - POI release`n`nSee the GitHub release notes for what changed.`n" + $t.Substring($t.IndexOf("`n## ")) }
Write-Host "Version set to $Version. Review with 'git diff', commit, then run the build workflow with tag v$Version."
