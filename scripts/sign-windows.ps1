# Use the current user's Windows certificate store. Never export the signing key.
param(
    [string]$Thumbprint = $env:FLUXDOCK_SIGNING_THUMBPRINT,
    [string]$TimestampUrl = $env:FLUXDOCK_TIMESTAMP_URL,
    [switch]$VerifyOnly
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$config = Get-Content -LiteralPath "$root\src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json
$installer = "$($config.productName)_$($config.version)_x64-setup.exe"
$Thumbprint = $Thumbprint -replace '\s', ''

function Assert-FluxDockSignature([string]$Path) {
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode') {
        throw "Windows did not validate an embedded signature on $Path ($($signature.Status))."
    }
    if (!$signature.TimeStamperCertificate) {
        throw "Missing signature timestamp on $Path."
    }
    if ($Thumbprint -and $signature.SignerCertificate.Thumbprint -ne $Thumbprint) {
        throw "Unexpected signing certificate on $Path."
    }
    Write-Host "$Path signed by $($signature.SignerCertificate.Subject)"
}

if ($VerifyOnly) {
    $download = Join-Path "$root\download" $installer
    Assert-FluxDockSignature $download
    Get-FileHash -LiteralPath $download -Algorithm SHA256
    return
}

if ($Thumbprint -notmatch '^[a-fA-F0-9]{40}$') {
    throw 'Set FLUXDOCK_SIGNING_THUMBPRINT to the 40-digit thumbprint of a trusted Windows code-signing certificate.'
}
$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Thumbprint -eq $Thumbprint }
if (!$cert -or !$cert.HasPrivateKey) {
    throw 'No matching code-signing certificate with an accessible key in CurrentUser\My.'
}
if ($cert.Subject -eq $cert.Issuer -or !$cert.Verify()) {
    throw 'A trusted, current, CA-issued code-signing certificate is required.'
}
if ($TimestampUrl -notmatch '^https?://' -or ![uri]::IsWellFormedUriString($TimestampUrl, 'Absolute')) {
    throw 'Set FLUXDOCK_TIMESTAMP_URL to the RFC 3161 timestamp URL supplied by your signing provider.'
}

# Pass a build-only Tauri override so ordinary development builds never request a key.
$windows = @{
    certificateThumbprint = $Thumbprint
    digestAlgorithm = 'sha256'
    timestampUrl = $TimestampUrl
    tsp = $true
}
$target = 'x86_64-pc-windows-msvc'
$output = Join-Path $root 'src-tauri\target\signed'
$release = Join-Path $output "$target\release"
$override = Join-Path $output 'signing.json'
$previousTarget = $env:CARGO_TARGET_DIR
Push-Location $root
try {
    $env:CARGO_TARGET_DIR = $output
    New-Item -ItemType Directory -Force -Path $output | Out-Null
    $json = @{ bundle = @{ windows = $windows } } | ConvertTo-Json -Depth 4
    [IO.File]::WriteAllText($override, $json)
    & node node_modules/@tauri-apps/cli/tauri.js build --target $target --bundles nsis --config $override
    if ($LASTEXITCODE -ne 0) { throw 'Tauri signed build failed.' }

    $setup = Join-Path $release "bundle\nsis\$installer"
    Assert-FluxDockSignature "$release\fluxdock.exe"
    Assert-FluxDockSignature $setup
    Write-Host "Verified installer at $setup"
    Write-Host "SHA-256 $((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash)"
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    Pop-Location
}
