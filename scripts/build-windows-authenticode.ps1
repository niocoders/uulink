<#
Create a Tauri v2 signCommand overlay without touching the ordinary client
configuration. The signer (and all fetched signing components) must be
provisioned on the build agent before invoking this script.
#>
[CmdletBinding()]
param([switch]$ConfigOnly)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$signer = Join-Path $PSScriptRoot 'windows-authenticode.ps1'
$overlay = @{
    bundle = @{ windows = @{ signCommand = @{
        cmd = 'powershell.exe'
        args = @('-NoLogo','-NoProfile','-NonInteractive','-File',$signer,'-Operation','Sign','-Path','%1')
    } } }
}
if ($ConfigOnly) { $overlay | ConvertTo-Json -Depth 10 -Compress; return }
& $signer -Operation Preflight

if ($env:CARGO_TARGET_DIR -or $env:CARGO_BUILD_TARGET) { throw 'Use a clean standard Windows x64 Tauri checkout, without a custom cargo target.' }
$release = Join-Path $repo 'client\target\release'
$artifacts = Join-Path $repo 'win-authenticode-artifacts'
# This deliberately rejects stale files rather than choosing an arbitrary old
# installer or silently deleting existing artifacts.
if ((Test-Path -LiteralPath $release) -or (Test-Path -LiteralPath $artifacts)) {
    throw 'Use a fresh checkout with no existing client target/release or signed artifacts.'
}
$config = Join-Path ([IO.Path]::GetTempPath()) ("uulink-authenticode-"+[Guid]::NewGuid().ToString('N')+".json")
try {
    [IO.File]::WriteAllText($config, ($overlay | ConvertTo-Json -Depth 10), (New-Object System.Text.UTF8Encoding($false)))
    Push-Location (Join-Path $repo 'web-ui')
    try {
        & npm.cmd ci
        if ($LASTEXITCODE -ne 0) { throw 'npm ci failed.' }
        & npm.cmd run build
        if ($LASTEXITCODE -ne 0) { throw 'Web UI build failed.' }
    } finally { Pop-Location }
    Push-Location (Join-Path $repo 'client')
    try {
        & cargo test --locked
        if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed.' }
        & npx.cmd --yes '@tauri-apps/cli@2.13.1' build --bundles nsis,msi --config $config
        if ($LASTEXITCODE -ne 0) { throw 'Signed Tauri build failed.' }
    } finally { Pop-Location }

    # The main executable was signed before bundling. Verify both installers too,
    # and do not upload anything unless every verification succeeds.
    $main = @(Get-ChildItem -LiteralPath $release -File -Filter '*.exe')
    if ($main.Count -ne 1 -or $main[0].Name -notin @('uulink-client.exe','UULink.exe')) {
        throw 'Expected exactly one known UULink main executable in target/release.'
    }
    $nsis = @(Get-ChildItem -LiteralPath (Join-Path $release 'bundle\nsis') -File -Filter '*-setup.exe')
    $msi = @(Get-ChildItem -LiteralPath (Join-Path $release 'bundle\msi') -File -Filter '*.msi')
    if ($nsis.Count -ne 1 -or $msi.Count -ne 1) { throw 'Expected one NSIS and one MSI installer.' }
    foreach ($item in @($main[0],$nsis[0],$msi[0])) { & $signer -Operation Verify -Path $item.FullName }
    New-Item -ItemType Directory -Path $artifacts | Out-Null
    Copy-Item -LiteralPath $nsis[0].FullName,$msi[0].FullName -Destination $artifacts
    Write-Host 'Verified Authenticode client installers are ready in win-authenticode-artifacts.'
} finally {
    if (Test-Path -LiteralPath $config) { Remove-Item -LiteralPath $config }
}
