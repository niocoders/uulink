# Fail-closed tests; never signs, installs a certificate, or builds the product.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$signer = Join-Path $PSScriptRoot 'windows-authenticode.ps1'
$builder = Join-Path $PSScriptRoot 'build-windows-authenticode.ps1'
foreach ($script in @($signer,$builder,$PSCommandPath)) {
    $tokens = $null; $errors = $null
    [System.Management.Automation.Language.Parser]::ParseFile($script,[ref]$tokens,[ref]$errors) | Out-Null
    if ($errors.Count -ne 0) { throw "Parse error in $script" }
}
$overlay = (& $builder -ConfigOnly) | ConvertFrom-Json
$command = $overlay.bundle.windows.signCommand
if ($command.cmd -ne 'powershell.exe' -or
    $command.args -notcontains $signer -or $command.args -notcontains 'Sign' -or
    @($command.args | Where-Object { $_ -eq '%1' }).Count -ne 1 -or
    $command.args -contains '-ExecutionPolicy') {
    throw 'Tauri custom sign command is incorrect.'
}
$kitRoot = Join-Path "${env:ProgramFiles(x86)}" 'Windows Kits\10\bin'
$tool = Get-ChildItem -LiteralPath $kitRoot -Directory |
    ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Sort-Object -Descending |
    Select-Object -First 1
if (-not $tool) { throw 'Windows SDK SignTool not found for verification tests.' }
$env:UULINK_WINDOWS_SIGNTOOL = $tool
$env:UULINK_WINDOWS_SIGN_PROVIDER = 'artifact-signing'
$env:UULINK_WINDOWS_PUBLISHER_SUBJECT = 'CN=Definitely Not The UULink Publisher'
$base = Join-Path ([IO.Path]::GetTempPath()) ("uulink-sign-test-"+[Guid]::NewGuid().ToString('N'))
New-Item -Path $base -ItemType Directory | Out-Null
$unsigned = Join-Path $base 'unsigned file.exe'
$wrongType = Join-Path $base 'unsigned file.txt'
try {
    Set-Content -LiteralPath $unsigned -Value 'unsigned test fixture'
    Set-Content -LiteralPath $wrongType -Value 'unsigned test fixture'
    function Expect-Rejection([scriptblock]$Action,[string]$Message) {
        try { & $Action } catch {
            if ($_.Exception.Message -notlike "*$Message*") { throw }
            Write-Host "Rejected as expected: $Message"
            return
        }
        throw "Expected rejection: $Message"
    }
    # Missing configuration or malformed inputs cannot silently continue.
    Expect-Rejection { & $signer -Operation Verify -Path $unsigned } 'Invalid, missing or unexpected'
    Expect-Rejection { & $signer -Operation Verify -Path $wrongType } 'Only Windows EXE'
    Expect-Rejection { & $signer -Operation Verify -Path (Join-Path $base 'missing.exe') } 'must be an existing'
    $env:UULINK_WINDOWS_SIGN_PROVIDER = 'unexpected-provider'
    Expect-Rejection { & $signer -Operation Verify -Path $unsigned } 'Unknown Windows signing provider'
    $env:UULINK_WINDOWS_SIGN_PROVIDER = 'artifact-signing'
    $env:UULINK_WINDOWS_PUBLISHER_SUBJECT = ''
    Expect-Rejection { & $signer -Operation Verify -Path $unsigned } 'Required signing configuration missing'
    $env:UULINK_WINDOWS_PUBLISHER_SUBJECT = 'CN=Definitely Not The UULink Publisher'
    Remove-Item Env:\UULINK_WINDOWS_ARTIFACT_DLIB -ErrorAction SilentlyContinue
    Expect-Rejection { & $signer -Operation Preflight } 'Required signing configuration missing'
    # Validate the publisher gate with an actual Microsoft-signed file.
    Expect-Rejection { & $signer -Operation Verify -Path $tool } 'Invalid, missing or unexpected'
} finally { Remove-Item -LiteralPath $base -Recurse -Force }
Write-Host 'Windows Authenticode failure-path tests and Tauri signCommand config passed.'
