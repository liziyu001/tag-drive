[CmdletBinding(DefaultParameterSetName = 'Enable')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Enable')]
    [string] $ExecutablePath,

    [Parameter(Mandatory, ParameterSetName = 'Disable')]
    [switch] $Disable
)

& "$PSScriptRoot\Set-ExplorerIntegration.ps1" -Verb QuickTag @PSBoundParameters
