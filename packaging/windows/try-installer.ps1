# Installs Meow, starts it twice, checks that it answers and uninstalls it again. -Signed also checks
# that everything from Meow has a valid signature.
param([Parameter(Mandatory)][string]$Installer, [switch]$Signed)
$ErrorActionPreference = 'Stop'

$folder = Join-Path ([IO.Path]::GetTempPath()) "meow-$PID"
$launcher = Join-Path $folder 'meow.exe'
$env:MEOW_DATA = "$folder-data"

function Invoke-Program([string]$Program, [string[]]$Arguments) {
    $process = Start-Process $Program $Arguments -PassThru
    # -Wait would also wait for the browser that the launcher starts. Without the handle there is no
    # exit code.
    $null = $process.Handle
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "$Program failed with $($process.ExitCode)" }
}

function Get-Browser {
    Get-Process meow -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -like "$folder\versions\*" }
}

Invoke-Program $Installer '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/DIR=$folder"
$size = (Get-ChildItem $folder -Recurse | Measure-Object Length -Sum).Sum
"Installer: {0:N0} MB, installed: {1:N0} MB" -f ((Get-Item $Installer).Length / 1MB), ($size / 1MB)

$capabilities = 'HKCU:\' + (Get-ItemPropertyValue HKCU:\Software\RegisteredApplications Meow)
$program = Get-ItemPropertyValue "$capabilities\URLAssociations" https
$command = (Get-Item "HKCU:\Software\Classes\$program\shell\open\command").GetValue('')
if ($command -ne "`"$launcher`" --meow-open `"%1`"") { throw "links would start: $command" }

if ($Signed) {
    $programs = $Installer, $launcher, "$folder\unins000.exe", "$folder\versions\*\meow*.exe",
        "$folder\versions\*\meow.dll", "$folder\versions\*\chrome_elf.dll"
    $signatures = Get-Item $programs | Get-AuthenticodeSignature
    $signatures | Format-Table Status, Path
    if ($signatures.Count -ne 7 -or $signatures.Status -ne 'Valid') { throw 'not completely signed' }
}

foreach ($start in 1..2) {
    Invoke-Program $launcher '--remote-debugging-port=9333', 'about:blank'
    $targets = $null
    foreach ($attempt in 1..60) {
        try { $targets = Invoke-RestMethod http://127.0.0.1:9333/json; break }
        catch { Start-Sleep -Milliseconds 500 }
    }
    if (-not $targets) { throw "start ${start}: Meow does not answer" }
    "Start ${start}: $(@($targets).Count) targets"
    Get-Browser | Stop-Process -Force
    while (Get-Browser) { Start-Sleep -Milliseconds 100 }
}

Invoke-Program (Join-Path $folder 'unins000.exe') '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
foreach ($attempt in 1..60) {
    if (-not (Test-Path $folder)) { break }
    Start-Sleep -Milliseconds 500
}
if (Test-Path $folder) { throw "left behind: $(Get-ChildItem $folder -Name)" }
foreach ($key in 'Clients\StartMenuInternet\Meow', 'Classes\MeowHTML') {
    if (Test-Path "HKCU:\Software\$key") { throw "left behind: $key" }
}
if ((Get-Item HKCU:\Software\RegisteredApplications).Property -contains 'Meow') {
    throw 'left behind in the list of programs'
}
Remove-Item -Recurse -Force $env:MEOW_DATA
'Uninstalled completely'
