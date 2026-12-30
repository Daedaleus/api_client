<#
.SYNOPSIS
    Adds a folder to the user's PATH or removes it (called by the setup program).

.DESCRIPTION
    Every other entry stays exactly as it is, also ones with variables like
    %USERPROFILE%. `-Key` is another registry key for trying it out.
#>
param(
    [Parameter(Mandatory)] [ValidateSet("add", "remove")] [string] $Action,
    [Parameter(Mandatory)] [string] $Folder,
    [string] $Key = "Environment"
)
$ErrorActionPreference = "Stop"
$name = "Path"
$registry = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($Key)
try {
    $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
    if ($registry.GetValueNames() -contains $name) { $kind = $registry.GetValueKind($name) }
    $old = [string] $registry.GetValue($name, "", "DoNotExpandEnvironmentNames")
    $Folder = $Folder.TrimEnd("\")
    $entries = @($old.Split(";") | Where-Object { $_ -and $_.TrimEnd("\") -ne $Folder })
    if ($Action -eq "add") { $entries += $Folder }
    $new = $entries -join ";"
    if ($new -ne $old) { $registry.SetValue($name, $new, $kind) }
}
finally { $registry.Close() }
# Removing a variable that does not exist changes nothing, but tells running
# programs to read the variables again.
[Environment]::SetEnvironmentVariable("CDOG_PATH_CHANGED", $null, "User")
