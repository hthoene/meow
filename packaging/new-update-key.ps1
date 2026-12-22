<#
.SYNOPSIS
Creates the pair of keys that updates of Meow are signed with. Run it once, in PowerShell on Windows:

    irm https://raw.githubusercontent.com/hthoene/meow/dev/packaging/new-update-key.ps1 | iex

.DESCRIPTION
The private key only passes through the clipboard. No file with it stays on the computer.
#>
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    # Not a newer version: 2.0 introduced keys that Meow cannot read.
    $address = 'https://github.com/jedisct1/minisign/releases/download/0.12/minisign-0.12-win64.zip'
    $checksum = '37b600344e20c19314b2e82813db2bfdcc408b77b876f7727889dbd46d539479'

    $folder = Join-Path ([IO.Path]::GetTempPath()) "meow-key-$([guid]::NewGuid())"
    New-Item -ItemType Directory $folder | Out-Null
    try {
        $archive = Join-Path $folder 'minisign.zip'
        Invoke-WebRequest $address -OutFile $archive -UseBasicParsing
        if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $checksum) {
            throw 'The download of minisign is damaged. Nothing was created.'
        }
        Expand-Archive $archive $folder
        $public = Join-Path $folder 'meow.pub'
        $private = Join-Path $folder 'meow.key'
        & (Join-Path $folder 'minisign-win64\x86_64\minisign.exe') -G -W -p $public -s $private | Out-Null
        if ($LASTEXITCODE -ne 0) { throw 'minisign could not create the keys.' }
        $publicKey = (Get-Content $public)[1]

        Set-Clipboard (Get-Content $private)[1]
        Write-Host ''
        Write-Host 'The PRIVATE key is in the clipboard now. Paste it in two places:'
        Write-Host '  1. NordPass, as a secure note "Meow update key". This is the only backup.'
        Write-Host '  2. GitHub, as the secret MEOW_UPDATE_SECRET_KEY of the environment release-signing:'
        Write-Host '     https://github.com/hthoene/meow/settings/environments'
        Write-Host ''
        do { $answer = Read-Host 'Type "done" once both are saved' } until ($answer -eq 'done')

        Set-Clipboard $publicKey
        Write-Host ''
        Write-Host 'This is the PUBLIC key. It is in the clipboard now and belongs in packaging/update-keys.txt:'
        Write-Host "  $publicKey"
        Write-Host ''
        Write-Host 'If the history of the clipboard is on (Windows + V), delete the private key there.'
    }
    finally {
        Remove-Item $folder -Recurse -Force
    }
}
