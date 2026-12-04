# Windows archive smoke test

Use a disposable archive, WinFsp, and a build of FFmpeg that includes `ffplay`. Run from the repository root in PowerShell. The fixture contains three copies of a generated 36-second video. The media and its hashes stay local.

## Build with a separate test catalog

```powershell
npm.cmd ci
$smokeId = 'io.tagdrive.smoke' + [guid]::NewGuid().ToString('N')
$smokeConfig = Join-Path $env:TEMP ($smokeId + '.json')
@{ identifier = $smokeId } | ConvertTo-Json -Compress |
    Set-Content -LiteralPath $smokeConfig -Encoding ASCII
try {
    npm.cmd run tauri build -- --debug --no-bundle --config $smokeConfig
    if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed.' }
} finally {
    Remove-Item -LiteralPath $smokeConfig
}
```

The build uses a separate catalog under `$env:LOCALAPPDATA\$smokeId`. Rebuild with `npm.cmd run tauri build -- --debug --no-bundle` after the smoke test to restore the regular executable.

## Create the archive

```powershell
$archive = Join-Path $env:TEMP ('tag-drive-smoke-' + [guid]::NewGuid())
$films = Join-Path $archive '日本映画'
$cutA = Join-Path $films '素材\cut A'
$cutB = Join-Path $films '素材\cut B'
$extras = Join-Path $films '補遺'
$null = New-Item -ItemType Directory -Path $cutA, $cutB, $extras
$first = Join-Path $cutA '電影 Film.mp4'
$second = Join-Path $cutB '電影 Film.mp4'
$extra = Join-Path $extras '片段 Extras.mp4'

ffmpeg -hide_banner -loglevel error -f lavfi -i 'testsrc2=size=320x180:rate=24' -t 36 -c:v libx264 -pix_fmt yuv420p -g 24 $first
if ($LASTEXITCODE -ne 0) { throw 'Fixture encoding failed.' }
Copy-Item -LiteralPath $first -Destination $second
Copy-Item -LiteralPath $first -Destination $extra

function Get-ArchiveManifest {
    Get-ChildItem -LiteralPath $archive -Force -Recurse |
        ForEach-Object {
            $relative = $_.FullName.Substring($archive.Length + 1)
            if ($_.PSIsContainer) { "directory $relative" }
            else { "$((Get-FileHash -LiteralPath $_.FullName).Hash) $relative" }
        } |
        Sort-Object
}

$before = Get-ArchiveManifest
& .\src-tauri\target\debug\tag-drive.exe $archive
```

## Tag, search, and mount

1. In Tag Drive, select the `日本映画` folder and give it the tag `珍藏`. Use **Add tag**. Select the two `電影 Film.mp4` files individually and give each the same tag. Give the copy in `cut B` a second tag, `除外`. Leave the extras file untagged.
2. Search for `+珍藏 -除外` and expect **2 matches**. Choose **Edit** on that history entry and change it to `+珍藏`. Search to save the edit, then choose **Run** on the edited entry. Both runs should report **3 matches**.
3. Mount the edited entry and choose **Open in Explorer**. In the drive root, open `日本映画`. It should contain `電影 Film.mp4` and `電影 Film (2).mp4` directly. The `素材`, `cut A`, and `cut B` levels are skipped.
4. Try creating a file on the mounted drive. Windows should reject it. Select the extras file in Tag Drive and add `珍藏`. The mounted folder should still contain two files. Run `Compare-Object $before (Get-ArchiveManifest)` in PowerShell and expect no output.

## Play and seek

Set `$drive` to the mounted root shown in Tag Drive, such as `Z:\`. Open a clip from that drive in FFplay.

```powershell
$drive = 'Z:\'
$mountedClip = Join-Path $drive '日本映画\電影 Film (2).mp4'
ffplay -autoexit -stats $mountedClip
```

Confirm that the test pattern moves and that the playback clock advances. Right-click about two-thirds across the video to seek forward, then right-click about one-third across to seek back. Confirm that playback resumes at each new position, then press **Q** to close FFplay. The left and right arrow keys also seek in 10-second steps. [FFplay controls](https://ffmpeg.org/ffplay.html#While-playing)

## Rename, remount, and exit

1. Choose **Unmount** and verify the old drive letter disappears. Rename the original file in `cut A` from the source archive as shown below. Run the edited search again and expect **4 matches**. Mount it and verify the projected folder contains `修復版 Film.mp4`, `電影 Film.mp4`, and `片段 Extras.mp4`.
2. Close Tag Drive normally with the result still mounted. Verify that Windows releases the drive letter. Compare the archive with the expected manifest below. The only expected source change is the rename you made.

```powershell
Rename-Item -LiteralPath $first -NewName '修復版 Film.mp4'

# Run after closing Tag Drive.
$expected = $before | ForEach-Object {
    $_.Replace('日本映画\素材\cut A\電影 Film.mp4', '日本映画\素材\cut A\修復版 Film.mp4')
}
Compare-Object ($expected | Sort-Object) (Get-ArchiveManifest)
```

Both manifest comparisons should produce no output. The archive path printed by `$archive` can then be removed.

## Verification result

On 2026-12-04, the Windows debug build passed this fixture with Explorer, WinFsp, and FFplay. The player clock advanced during playback, jumped forward to about 25 seconds and back to about 11 seconds, and continued after both seeks. The mounted write failed, both manifest comparisons passed, and normal exit released the drive letter.
