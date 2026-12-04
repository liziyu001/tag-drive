[CmdletBinding(DefaultParameterSetName = 'Enable')]
param(
    [Parameter(Mandatory)]
    [ValidateSet('QuickTag', 'OpenFolder')]
    [string] $Verb,

    [Parameter(Mandatory, ParameterSetName = 'Enable')]
    [string] $ExecutablePath,

    [Parameter(Mandatory, ParameterSetName = 'Disable')]
    [switch] $Disable
)

$ErrorActionPreference = 'Stop'
if ($Verb -eq 'OpenFolder') {
    $verbPaths = @('Software\Classes\Directory\shell\TagDrive.OpenFolder')
    $label = 'Open with Tag Drive'
    $launch = '"{0}" "%1"'
} else {
    $verbPaths = @(
        'Software\Classes\*\shell\TagDrive.QuickTag',
        'Software\Classes\Directory\shell\TagDrive.QuickTag'
    )
    $label = 'Tag with Tag Drive' + [char]0x2026
    $launch = '"{0}" --quick-tag "%1"'
}

if ($Disable) {
    foreach ($verbPath in $verbPaths) {
        [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($verbPath, $false)
    }
} else {
    $executable = Get-Item -LiteralPath $ExecutablePath
    if ($executable -isnot [IO.FileInfo] -or $executable.Extension -ne '.exe') {
        throw 'Choose a Tag Drive executable.'
    }

    $command = $launch -f $executable.FullName
    foreach ($verbPath in $verbPaths) {
        $verbKey = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($verbPath)
        try {
            $verbKey.SetValue('MUIVerb', $label)
            $verbKey.SetValue('MultiSelectModel', 'Single')
            $invocation = $verbKey.CreateSubKey('command')
            try {
                $invocation.SetValue('', $command)
            } finally {
                $invocation.Dispose()
            }
        } finally {
            $verbKey.Dispose()
        }
    }
}

if (-not ('TagDrive.ExplorerNotifications' -as [type])) {
    Add-Type -Namespace TagDrive -Name ExplorerNotifications -MemberDefinition @'
    [System.Runtime.InteropServices.DllImport("shell32.dll")]
    public static extern void SHChangeNotify(int eventId, uint flags, System.IntPtr first, System.IntPtr second);
'@
}
[TagDrive.ExplorerNotifications]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)

if ($Disable) {
    Write-Output "Removed $label for this Windows account."
} else {
    Write-Output "Enabled $label for this Windows account."
}
