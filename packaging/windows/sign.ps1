<#
.SYNOPSIS
Signs programs for Windows with a certificate from the store of the user and checks the result.

.DESCRIPTION
`cargo xtask package` calls it if MEOW_SIGN_SCRIPT names it. The certificate comes from SimplySign
Desktop, which has to be logged in. MEOW_CERTIFICATE is its thumbprint and only needed if there are
several.
#>
param([Parameter(Mandatory, ValueFromRemainingArguments)][string[]] $Files)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$codeSigning = '1.3.6.1.5.5.7.3.3'
$tries = 4

$signTool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" |
    Sort-Object { [version] $_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $signTool) { throw 'signtool.exe is missing. It comes with the Windows SDK.' }

$certificates = @(Get-ChildItem Cert:\CurrentUser\My | Where-Object {
        $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date) -and
        $_.EnhancedKeyUsageList.ObjectId -contains $codeSigning -and
        (-not $env:MEOW_CERTIFICATE -or $_.Thumbprint -eq $env:MEOW_CERTIFICATE)
    })
if ($certificates.Count -ne 1) {
    throw "Found $($certificates.Count) matching certificates instead of one: $($certificates.Thumbprint)"
}

$arguments = @('/sha1', $certificates[0].Thumbprint, '/fd', 'sha256', '/tr', 'http://time.certum.pl',
    '/td', 'sha256', '/d', 'Meow', '/du', 'https://github.com/hthoene/meow')
foreach ($file in $Files) {
    # The time server and the key in the cloud answer over the network.
    foreach ($try in 1..$tries) {
        & $signTool sign @arguments $file
        if ($LASTEXITCODE -eq 0) { break }
        if ($try -eq $tries) { throw "Cannot sign $file" }
        Start-Sleep -Seconds (15 * $try)
    }
    & $signTool verify /pa /q $file
    if ($LASTEXITCODE -ne 0) { throw "The signature of $file is not valid" }
}
