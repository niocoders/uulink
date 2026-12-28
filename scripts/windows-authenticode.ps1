<#
Sign or verify a single local Windows executable/installer.
Never installs certificates or changes trust stores. The caller must provision a
publicly trusted code-signing identity outside this repository.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Sign','Verify','Preflight')][string]$Operation,
    [string]$Path
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Windows Authenticode requires Windows.' }

function Require-Env([string]$Name) {
    $value = [Environment]::GetEnvironmentVariable($Name)
    if ([string]::IsNullOrWhiteSpace($value)) { throw "Required signing configuration missing: $Name" }
    return $value
}
function Require-File([string]$File, [string]$Label) {
    if (-not [IO.Path]::IsPathRooted($File) -or
        -not (Test-Path -LiteralPath $File -PathType Leaf)) {
        throw "$Label must be an existing absolute file path."
    }
    $item = Get-Item -LiteralPath $File
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw "$Label must not be a reparse point."
    }
    return $item.FullName
}
$provider = Require-Env 'UULINK_WINDOWS_SIGN_PROVIDER'
if ($provider -cnotin @('hsm','artifact-signing')) { throw 'Unknown Windows signing provider.' }
$publisher = Require-Env 'UULINK_WINDOWS_PUBLISHER_SUBJECT'
$signTool = Require-File (Require-Env 'UULINK_WINDOWS_SIGNTOOL') 'SignTool'
$signToolSignature = Get-AuthenticodeSignature -LiteralPath $signTool
if ($signToolSignature.Status -ne 'Valid' -or
    $null -eq $signToolSignature.SignerCertificate -or
    $signToolSignature.SignerCertificate.Subject -notmatch '(^|,\s*)O=Microsoft Corporation(,|$)') {
    throw 'SignTool is not a valid Microsoft-signed executable.'
}

$thumbprint = $null
$signArgs = @('sign','/fd','SHA256')
if ($provider -ceq 'hsm') {
    # Select the provider-backed certificate in the CURRENT user's My store
    # precisely; never import a private key or choose an arbitrary certificate.
    $thumbprint = (Require-Env 'UULINK_WINDOWS_CERT_THUMBPRINT').Replace(' ','').ToUpperInvariant()
    if ($thumbprint -notmatch '^[A-F0-9]{40}$') { throw 'Invalid code-signing certificate thumbprint.' }
    if ($Operation -ne 'Verify') {
        $certPath = "Cert:\CurrentUser\My\$thumbprint"
        if (-not (Test-Path -LiteralPath $certPath)) { throw 'Provision the approved HSM/provider code-signing certificate first.' }
        $cert = Get-Item -LiteralPath $certPath
        $now = Get-Date
        if (-not $cert.HasPrivateKey -or $cert.Subject -cne $publisher -or
            $cert.NotBefore -gt $now -or $cert.NotAfter -lt $now) {
            throw 'Code-signing certificate availability, identity or validity failed.'
        }
        $codeSigningEku = @(
            foreach ($extension in $cert.Extensions) {
                if ($extension -is [System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]) {
                    $extension.EnhancedKeyUsages | Where-Object { $_.Value -eq '1.3.6.1.5.5.7.3.3' }
                }
            }
        )
        if ($codeSigningEku.Count -eq 0) {
            throw 'The certificate lacks the explicit Code Signing EKU.'
        }
    }
    $timestamp = Require-Env 'UULINK_WINDOWS_TIMESTAMP_URL'
    $timestampUri = [Uri]$timestamp
    if (-not $timestampUri.IsAbsoluteUri -or $timestampUri.Scheme -ne 'https' -or
        $timestampUri.UserInfo -or $timestampUri.Fragment) {
        throw 'Set a trusted HTTPS RFC3161 timestamp service provided by your CA.'
    }
    $signArgs += @('/s','My','/sha1',$thumbprint,'/tr',$timestamp,'/td','SHA256')
} else {
    if ($Operation -ne 'Verify') {
        $dlib = Require-File (Require-Env 'UULINK_WINDOWS_ARTIFACT_DLIB') 'Artifact Signing dlib'
        $metadata = Require-File (Require-Env 'UULINK_WINDOWS_ARTIFACT_METADATA') 'Artifact Signing metadata'
        $details = Get-Content -LiteralPath $metadata -Raw | ConvertFrom-Json
        if ($details.Endpoint -cnotmatch '^https://[a-z0-9]+\.codesigning\.azure\.net/?$' -or
            [string]::IsNullOrWhiteSpace($details.CodeSigningAccountName) -or
            [string]::IsNullOrWhiteSpace($details.CertificateProfileName)) {
            throw 'Artifact Signing metadata must refer to an approved regional Microsoft endpoint and profile.'
        }
        # Microsoft recommends this RFC3161 endpoint; responses are cryptographically
        # signed and validated. It does not receive login credentials or private keys.
        $signArgs += @('/tr','http://timestamp.acs.microsoft.com','/td','SHA256','/dlib',$dlib,'/dmdf',$metadata)
    }
}

if ($Operation -eq 'Preflight') {
    Write-Host 'Signing configuration is present; actual trust is verified after signing.'
    return
}
if ([string]::IsNullOrWhiteSpace($Path)) { throw 'A single local file path is required.' }
$resolvedPath = if ([IO.Path]::IsPathRooted($Path)) { $Path } else { Join-Path (Get-Location).Path $Path }
$file = Require-File $resolvedPath 'Signing target'
if ([IO.Path]::GetExtension($file).ToLowerInvariant() -notin @('.exe','.msi','.dll')) {
    throw 'Only Windows EXE, MSI and DLL application artifacts are accepted.'
}

function Verify-Signature([string]$Target) {
    $sig = Get-AuthenticodeSignature -LiteralPath $Target
    if ($sig.Status -ne 'Valid' -or $null -eq $sig.SignerCertificate -or
        $sig.SignerCertificate.Subject -cne $publisher) {
        throw "Invalid, missing or unexpected Authenticode publisher: $([IO.Path]::GetFileName($Target))"
    }
    if ($provider -ceq 'hsm' -and $sig.SignerCertificate.Thumbprint -cne $thumbprint) {
        throw 'Authenticode certificate thumbprint mismatch.'
    }
    if ($null -eq $sig.TimeStamperCertificate) { throw 'Missing RFC3161 timestamp.' }
    & $signTool verify /pa /all /tw $Target
    if ($LASTEXITCODE -ne 0) { throw "SignTool verification failed ($LASTEXITCODE)." }
    Write-Host "Authenticode publisher, trust and timestamp verified: $([IO.Path]::GetFileName($Target))"
}

if ($Operation -eq 'Sign') {
    $before = Get-AuthenticodeSignature -LiteralPath $file
    if ($before.Status -eq 'NotSigned') {
        & $signTool @signArgs $file
        if ($LASTEXITCODE -ne 0) { throw "SignTool signing failed ($LASTEXITCODE)." }
    } else {
        # Build tools may ask to sign the same file more than once. Reverify it.
        # Never replace a different or damaged existing signature.
        Verify-Signature $file
        return
    }
}
Verify-Signature $file
