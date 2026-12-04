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
$legacyQuickTagPaths = @(
    'Software\Classes\*\shell\TagDrive.QuickTag',
    'Software\Classes\Directory\shell\TagDrive.QuickTag'
)
$quickTagClsid = '{0EBEC362-F901-4D20-84D8-A791132C2DAC}'
$quickTagServer = "Software\Classes\CLSID\$quickTagClsid"
if ($Verb -eq 'OpenFolder') {
    $verbPaths = @('Software\Classes\Directory\shell\TagDrive.OpenFolder')
    $label = 'Open with Tag Drive'
    $launch = '"{0}" "%1"'
} else {
    $verbPaths = @('Software\Classes\AllFilesystemObjects\shell\TagDrive.QuickTag')
    $label = 'Tag with Tag Drive' + [char]0x2026
}

if ($Disable) {
    foreach ($verbPath in $verbPaths) {
        [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($verbPath, $false)
    }
    if ($Verb -eq 'QuickTag') {
        [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($quickTagServer, $false)
    }
} else {
    $executable = Get-Item -LiteralPath $ExecutablePath
    if ($executable -isnot [IO.FileInfo] -or $executable.Extension -ne '.exe') {
        throw 'Choose a Tag Drive executable.'
    }

    if ($Verb -eq 'QuickTag') {
        $serverKey = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("$quickTagServer\LocalServer32")
        try {
            $serverKey.SetValue('', ('"{0}" --explorer-command-server' -f $executable.FullName))
        } finally {
            $serverKey.Dispose()
        }
    }
    foreach ($verbPath in $verbPaths) {
        $verbKey = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($verbPath)
        try {
            $verbKey.SetValue('MUIVerb', $label)
            $invocation = $verbKey.CreateSubKey('command')
            try {
                if ($Verb -eq 'QuickTag') {
                    $verbKey.SetValue('MultiSelectModel', 'Player')
                    $invocation.SetValue('', '')
                    $invocation.SetValue('DelegateExecute', $quickTagClsid)
                } else {
                    $verbKey.SetValue('MultiSelectModel', 'Single')
                    $invocation.SetValue('', ($launch -f $executable.FullName))
                }
            } finally {
                $invocation.Dispose()
            }
        } finally {
            $verbKey.Dispose()
        }
    }
}

if ($Verb -eq 'QuickTag') {
    foreach ($verbPath in $legacyQuickTagPaths) {
        [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($verbPath, $false)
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
