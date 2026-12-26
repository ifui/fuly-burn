#requires -Version 5.1
<#
.SYNOPSIS
Sign a Windows PE artifact with an Authenticode certificate and an RFC 3161 timestamp.

.PARAMETER Path
Executable or installer to sign in place.

.PARAMETER CertificateThumbprint
SHA-1 thumbprint of an already-installed code-signing certificate with an accessible private key.

.PARAMETER PfxPath
PKCS#12 file containing the code-signing certificate and its private key. The certificate is
imported into Cert:\CurrentUser\My for this invocation and removed again in a finally block.

.PARAMETER PfxPassword
Password for PfxPath. Defaults to $env:WINDOWS_CODESIGN_PFX_PASSWORD. The password is never logged.

.PARAMETER TimestampUrl
RFC 3161 timestamp authority URL. Defaults to DigiCert's public timestamp service.

.PARAMETER SignTool
Path to signtool.exe. Defaults to PATH or the newest x64 Windows SDK installation.

.PARAMETER AllowUntrustedTest
Accept a signature whose chain is not trusted by this machine. Only for local self-signed testing;
release signing must leave this switch off so the script verifies a trusted Authenticode chain.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Path,

    [string]$CertificateThumbprint = "",

    [string]$PfxPath = "",

    [string]$PfxPassword = $env:WINDOWS_CODESIGN_PFX_PASSWORD,

    [string]$TimestampUrl = "http://timestamp.digicert.com",

    [string]$SignTool = "",

    [switch]$AllowUntrustedTest
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    throw "Artifact not found: $Path"
}
$artifact = (Resolve-Path -LiteralPath $Path).Path
$hasThumbprint = -not [string]::IsNullOrWhiteSpace($CertificateThumbprint)
$hasPfx = -not [string]::IsNullOrWhiteSpace($PfxPath)
if ($hasThumbprint -eq $hasPfx) {
    throw "Pass exactly one of -CertificateThumbprint or -PfxPath."
}
if ($hasThumbprint -and $CertificateThumbprint -notmatch "^[0-9A-Fa-f]{40}$") {
    throw "CertificateThumbprint must be a 40-digit SHA-1 thumbprint."
}
if ([string]::IsNullOrWhiteSpace($TimestampUrl)) {
    throw "TimestampUrl must not be empty."
}

if ([string]::IsNullOrWhiteSpace($SignTool)) {
    $command = Get-Command "signtool.exe" -ErrorAction SilentlyContinue
    if ($null -ne $command) {
        $SignTool = $command.Source
    } elseif (-not [string]::IsNullOrWhiteSpace(${env:ProgramFiles(x86)})) {
        $kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
        if (Test-Path -LiteralPath $kits -PathType Container) {
            $SignTool = Get-ChildItem -LiteralPath $kits -Directory |
                Sort-Object Name -Descending |
                ForEach-Object { Join-Path $_.FullName "x64\signtool.exe" } |
                Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
                Select-Object -First 1
            if ($null -eq $SignTool) {
                $SignTool = ""
            }
        }
    }
    if ([string]::IsNullOrWhiteSpace($SignTool)) {
        throw "signtool.exe not found. Install the Windows SDK or pass -SignTool <path>."
    }
}
if (-not (Test-Path -LiteralPath $SignTool -PathType Leaf)) {
    throw "signtool.exe not found: $SignTool"
}

$importedThumbprint = $null
try {
    if ($hasPfx) {
        if (-not (Test-Path -LiteralPath $PfxPath -PathType Leaf)) {
            throw "PFX file not found: $PfxPath"
        }
        if ([string]::IsNullOrEmpty($PfxPassword)) {
            throw "A PFX password is required. Set WINDOWS_CODESIGN_PFX_PASSWORD or pass -PfxPassword."
        }
        $securePassword = ConvertTo-SecureString -String $PfxPassword -AsPlainText -Force
        $pfx = Import-PfxCertificate -FilePath $PfxPath -CertStoreLocation "Cert:\CurrentUser\My" -Password $securePassword
        $importedThumbprint = $pfx.Thumbprint
        $thumbprint = $importedThumbprint
    } else {
        $thumbprint = $CertificateThumbprint.ToUpperInvariant()
        $certificate = Get-ChildItem "Cert:\CurrentUser\My", "Cert:\LocalMachine\My" |
            Where-Object { $_.Thumbprint -eq $thumbprint } |
            Select-Object -First 1
        if ($null -eq $certificate) {
            throw "Code-signing certificate $thumbprint was not found in CurrentUser\My or LocalMachine\My."
        }
        if (-not $certificate.HasPrivateKey) {
            throw "Code-signing certificate $thumbprint has no accessible private key."
        }
    }

    & $SignTool sign /sha1 $thumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 $artifact
    if ($LASTEXITCODE -ne 0) {
        throw "signtool.exe failed with exit code $LASTEXITCODE"
    }

    $signature = Get-AuthenticodeSignature -LiteralPath $artifact
    if ($signature.Status -ne "Valid" -and -not $AllowUntrustedTest) {
        throw "Signature verification failed: $($signature.Status) - $($signature.StatusMessage). Supply a trusted certificate or use -AllowUntrustedTest only for local testing."
    }
    if ($null -eq $signature.SignerCertificate -or $signature.SignerCertificate.Thumbprint -ne $thumbprint) {
        throw "Signature verification did not report the expected signer certificate."
    }
    if ($null -eq $signature.TimeStamperCertificate) {
        throw "Signature has no RFC 3161 timestamp. Check TimestampUrl and network access."
    }
    $hash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash
    Write-Host ("Signed: {0}" -f $artifact)
    Write-Host ("Signer: {0} ({1})" -f $signature.SignerCertificate.Subject, $thumbprint)
    Write-Host ("Signature status: {0}" -f $signature.Status)
    Write-Host ("SHA-256: {0}" -f $hash)
} finally {
    if ($null -ne $importedThumbprint) {
        Remove-Item -LiteralPath "Cert:\CurrentUser\My\$importedThumbprint" -Force -ErrorAction SilentlyContinue
    }
}
