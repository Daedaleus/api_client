<#
.SYNOPSIS
    Installs the app with the setup program and with the MSI, calls the command
    line runner by its name and uninstalls again.

.DESCRIPTION
    For the release pipeline: it changes the PATH of the user and the system
    and removes an installed CDog, so do not run it on your own computer.
#>
param([Parameter(Mandatory)] [string] $Folder)
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "Only for the release pipeline, see the description." }

function Invoke-Program([string] $Program, [string[]] $Arguments) {
    $process = Start-Process $Program -ArgumentList $Arguments -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Program ended with $($process.ExitCode)" }
}

# The folders in which a terminal opened now would find the runner.
function Find-Runner([string] $Scope) {
    "$([Environment]::GetEnvironmentVariable("Path", $Scope))".Split(";") |
        Where-Object { $_ -and (Test-Path (Join-Path $_ "clidog.exe")) }
}

# The folder of the installed app.
function Get-Installed([string] $Scope) {
    $found = @(Find-Runner $Scope)
    if ($found.Count -ne 1) { throw "clidog is in $($found.Count) folders of PATH ($Scope)" }
    & (Join-Path $found[0] "clidog.exe") --version | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "clidog does not run" }
    if (-not (Test-Path (Join-Path $found[0] "cdog.exe"))) { throw "the app is missing" }
    $found[0]
}

$setup = (Get-ChildItem $Folder -Filter "*-setup.exe").FullName
$before = "$([Environment]::GetEnvironmentVariable("Path", "User"))".Trim(";")
Invoke-Program $setup "/S"
# Again, as with an update: the folder is in PATH only once.
Invoke-Program $setup "/S"
$installed = Get-Installed "User"
# `_?=` keeps the uninstaller from going on in a copy of itself.
Invoke-Program (Join-Path $installed "uninstall.exe") "/S", "_?=$installed"
$after = "$([Environment]::GetEnvironmentVariable("Path", "User"))".Trim(";")
if ($after -ne $before) { throw "the user's PATH is not as before" }
Write-Host "Setup program: ok"

$msi = (Get-ChildItem $Folder -Filter "*.msi").FullName
Invoke-Program "msiexec.exe" "/i", "`"$msi`"", "/qn", "/norestart"
Get-Installed "Machine" | Out-Null
Invoke-Program "msiexec.exe" "/x", "`"$msi`"", "/qn", "/norestart"
if (@(Find-Runner "Machine").Count -ne 0) { throw "clidog is still in PATH" }
Write-Host "MSI: ok"
