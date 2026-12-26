#requires -Version 5.1
<#
.SYNOPSIS
Build the Windows x64 installer with cargo-packager's NSIS backend.

.DESCRIPTION
Packages the existing crates\target\release\fuly-burn.exe with cargo-packager
0.11.8 and its maintained NSIS template. The package settings (product name,
architecture, per-machine installation and Simplified Chinese UI) live in
crates\fuly-burn-fui\Cargo.toml.

.PARAMETER Packager
Path to cargo-packager.exe. Defaults to PATH and then %USERPROFILE%\.cargo\bin.

.PARAMETER OutputDir
Directory for the stable installer filename. Defaults to <repo>\dist.
#>
[CmdletBinding()]
param(
    [string]$Packager = "",
    [string]$OutputDir = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\..\..')).Path
$cratesDir = Join-Path $repoRoot 'crates'
$cargoTomlPath = Join-Path $cratesDir 'Cargo.toml'
$cargoToml = Get-Content -LiteralPath $cargoTomlPath -Raw -Encoding UTF8
$workspaceSection = [regex]::Match(
    $cargoToml,
    '(?ms)^\[workspace\.package\]\s*\r?\n(?<body>.*?)(?=^\[|\z)'
)
if (-not $workspaceSection.Success) {
    throw "Cannot find [workspace.package] in $cargoTomlPath"
}
$versionMatch = [regex]::Match(
    $workspaceSection.Groups['body'].Value,
    '(?m)^version\s*=\s*"([^"]+)"\s*$'
)
if (-not $versionMatch.Success) {
    throw "Cannot read [workspace.package].version from $cargoTomlPath"
}
$version = $versionMatch.Groups[1].Value

function Get-IcaclsText {
    param([Parameter(Mandatory = $true)][string]$Path)
    $output = & icacls.exe $Path 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "icacls.exe failed for ${Path}: $($output -join ' ')"
    }
    return ($output | Out-String)
}

function Test-LowIntegrityLabel {
    param([Parameter(Mandatory = $true)][string]$AclText)
    return ($AclText -match 'Mandatory Label\\(?:Low|Untrusted) Mandatory Level')
}

if ([string]::IsNullOrWhiteSpace($Packager)) {
    $command = Get-Command 'cargo-packager.exe' -ErrorAction SilentlyContinue
    if ($null -ne $command) {
        $Packager = $command.Source
    } elseif (-not [string]::IsNullOrWhiteSpace($env:USERPROFILE)) {
        $candidate = Join-Path $env:USERPROFILE '.cargo\bin\cargo-packager.exe'
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            $Packager = $candidate
        }
    }
    if ([string]::IsNullOrWhiteSpace($Packager)) {
        throw 'cargo-packager.exe not found. Run: cargo install cargo-packager --version 0.11.8 --locked'
    }
}
if (-not (Test-Path -LiteralPath $Packager -PathType Leaf)) {
    throw "cargo-packager.exe not found: $Packager"
}
$Packager = (Resolve-Path -LiteralPath $Packager).Path
$packagerVersion = & $Packager --version
if ($LASTEXITCODE -ne 0) {
    throw "cargo-packager --version failed with exit code $LASTEXITCODE"
}
$packagerVersion = ($packagerVersion | Out-String).Trim()
if ($packagerVersion -ne 'cargo-packager 0.11.8') {
    throw "Expected cargo-packager 0.11.8 (the NSIS template verified with this project), got: $packagerVersion"
}

$binary = Join-Path $cratesDir 'target\release\fuly-burn.exe'
if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
    throw "Release binary not found: $binary. Run cargo build --release -p fuly-burn-fui --locked first."
}

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $repoRoot 'dist'
}
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$OutputDir = (Resolve-Path -LiteralPath $OutputDir).Path

# A workspace root with a Low mandatory label must not make the installer inherit Low.
# Such a process cannot create its extraction directory under the Medium-integrity %TEMP%.
if (Test-LowIntegrityLabel -AclText (Get-IcaclsText -Path $OutputDir)) {
    Write-Host "Output directory inherits a Low integrity label; restoring Medium: $OutputDir"
    $output = & icacls.exe $OutputDir /setintegritylevel '(OI)(CI)Medium' /T /C 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "icacls.exe failed to restore Medium integrity on ${OutputDir}: $($output -join ' ')"
    }
    if (Test-LowIntegrityLabel -AclText (Get-IcaclsText -Path $OutputDir)) {
        throw "Output directory still has a Low integrity label after repair: $OutputDir"
    }
}

Write-Host "Building fuly-burn $version installer with $packagerVersion"
Push-Location -LiteralPath $cratesDir
try {
    & $Packager --release --packages fuly-burn-fui --formats nsis
    $packExit = $LASTEXITCODE
} finally {
    Pop-Location
}
if ($packExit -ne 0) {
    throw "cargo-packager failed with exit code $packExit"
}

$generated = Join-Path $cratesDir "target\release\fuly-burn_${version}_x64-setup.exe"
if (-not (Test-Path -LiteralPath $generated -PathType Leaf)) {
    throw "cargo-packager succeeded but did not produce $generated"
}
if (Test-LowIntegrityLabel -AclText (Get-IcaclsText -Path $generated)) {
    throw "Generated installer inherited a Low or Untrusted integrity label: $generated"
}

$installer = Join-Path $OutputDir 'fuly-burn-windows-x64-setup.exe'
Copy-Item -LiteralPath $generated -Destination $installer -Force
if (Test-LowIntegrityLabel -AclText (Get-IcaclsText -Path $installer)) {
    throw "Installer inherited a Low or Untrusted integrity label and would fail to write %TEMP%: $installer"
}
$file = Get-Item -LiteralPath $installer
$hash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash
Write-Host ("Installer: {0} ({1:N0} bytes, SHA-256 {2})" -f $file.FullName, $file.Length, $hash)
