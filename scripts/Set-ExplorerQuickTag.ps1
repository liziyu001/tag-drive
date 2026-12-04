[CmdletBinding(DefaultParameterSetName = 'Enable')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Enable')]
    [string] $ExecutablePath,

    [Parameter(Mandatory, ParameterSetName = 'Disable')]
    [switch] $Disable
)

$ErrorActionPreference = 'Stop'
$verbPaths = @(
    'Software\Classes\*\shell\TagDrive.QuickTag',
    'Software\Classes\Directory\shell\TagDrive.QuickTag'
)

if ($Disable) {
    foreach ($verbPath in $verbPaths) {
        [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($verbPath, $false)
    }
} else {
    $executable = Get-Item -LiteralPath $ExecutablePath
    if ($executable -isnot [IO.FileInfo] -or $executable.Extension -ne '.exe') {
        throw 'Choose a Tag Drive executable.'
    }

    $label = 'Tag with Tag Drive' + [char]0x2026
    $command = '"{0}" --quick-tag "%1"' -f $executable.FullName
    foreach ($verbPath in $verbPaths) {
        $verb = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($verbPath)
        try {
            $verb.SetValue('MUIVerb', $label)
            $verb.SetValue('MultiSelectModel', 'Single')
            $invocation = $verb.CreateSubKey('command')
            try {
                $invocation.SetValue('', $command)
            } finally {
                $invocation.Dispose()
            }
        } finally {
            $verb.Dispose()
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
    Write-Output 'Removed the Tag Drive Explorer command for this Windows account.'
} else {
    Write-Output 'Enabled the Tag Drive Explorer command for this Windows account.'
}
