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

1. In **Selected item**, give `日本映画` the tag `珍藏`. Select the first `電影 Film.mp4` in the tree and the second through **Item path**. Both should show the inherited chip and its source. Give the copy in `cut B` the explicit tag `除外`.
2. Search for `+珍藏 -除外` and expect **2 files and 5 folders matched**. Use **Actions → Edit** to change the history entry to `+珍藏`. Save and rerun it. Both runs should report **3 files and 5 folders matched**. A blank query should report **3 files and 6 folders matched**, including the opened archive root.
3. Mount `+珍藏` and choose **Open in Explorer**. The mounted `日本映画` folder should preserve the hierarchy, including `素材\cut A`, `素材\cut B`, and `補遺`, because each directory inherits the tag.
4. Try creating a file on the mounted drive. Windows should reject it. Copy a source file into `補遺` while the drive is mounted. Refresh Explorer and verify the new file is absent. Remove the temporary copy from the source. The source manifest comparison should show no differences.

## Play and seek

Set `$drive` to the mounted root shown in Tag Drive, such as `Z:\`. Open a clip from that drive in FFplay.

```powershell
$drive = 'Z:\'
$mountedClip = Join-Path $drive '日本映画\素材\cut B\電影 Film.mp4'
ffplay -autoexit -stats $mountedClip
```

Confirm that the test pattern moves and that the playback clock advances. Right-click about two-thirds across the video to seek forward, then right-click about one-third across to seek back. Confirm that playback resumes at each new position, then press **Q** to close FFplay. The left and right arrow keys also seek in 10-second steps. [FFplay controls](https://ffmpeg.org/ffplay.html#While-playing)

## Rename, remount, and exit

1. Choose **Unmount** and verify the old drive letter disappears. Rename the original file in `cut A` from the source archive as shown below. Rerun `+珍藏` and expect **3 files and 5 folders matched**. Remount and verify that `素材\cut A` contains `修復版 Film.mp4`.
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

## Frontend checks

- Check the split workspace at 1040 × 700 and the stacked workspace at 800 × 600. At 125% scaling, use a long mixed-language path and confirm the actions and path text remain reachable without horizontal scrolling.
- Check light, dark, and Windows contrast appearances. Tab to a history row's **Actions** button, open it with **Down Arrow**, and confirm **Escape** returns focus to the button. Choose **Edit** with the keyboard and confirm the query field receives focus.
- Test Japanese and Chinese composition in **Tag name** and **Tag query**. Finish composing a phrase, verify the current action has not run, then submit it. Cancel a native picker while an item is selected and confirm its tags remain visible.
- With a search mounted, open a different archive directory. Verify the strip still shows the source and query for the active mount. Unmount before mounting a query in the new directory.

## Search assistance checks

- With the fixture tags assigned, open **Build query**. Put `珍藏` in **Require all** and `除外` in **Exclude**. Verify the text becomes `+珍藏 -除外` and Search still reports **2 files and 5 folders matched**. Move between the groups by editing the text and verify they reflect the same query.
- Type `+珍 -除外` and place the caret after `珍`. Highlight `珍藏` and press **Enter**. Verify the rest of the expression stays intact, the required chip updates, and history updates only after the next explicit Search. Test a partial quoted term and Japanese and Chinese IME composition as well.
- Open a narrower archive directory or remove a tag's last assignment. Verify the scoped tag list refreshes. A typed or remembered term outside that list should still appear in its group and remain removable.

## Archive item picker checks

Use a separate archive so the additional files do not affect the media manifest.

```powershell
$pickerArchive = Join-Path $env:TEMP ('tag-drive-picker-' + [guid]::NewGuid())
$photos = Join-Path $pickerArchive '写真'
$notes = Join-Path $pickerArchive '資料'
$null = New-Item -ItemType Directory -Path $photos, $notes
[IO.File]::WriteAllText((Join-Path $notes '内部.txt'), 'Fingerprint fixture')
1..10000 | ForEach-Object {
    [IO.File]::WriteAllBytes((Join-Path $photos ('photo-{0:D5}.jpg' -f $_)), [byte[]]@())
}
& .\src-tauri\target\debug\tag-drive.exe $pickerArchive
```

1. Select the archive root. Expand `写真` and use **Home**, **End**, and the arrow keys to navigate, including to `photo-10000.jpg`. In WebView developer tools, evaluate `document.querySelectorAll('.archive-tree [data-row]').length` at the start, middle, and end of the folder. Expect at most 200 rendered rows and a bounded tree in both workspace layouts.
2. Enter `"写真\photo-10000.jpg"` in **Item path**. Confirm the last photo scrolls into view and is highlighted. Collapse its ancestor and check that the selected photo and its tags are still available. Reopen the branch and check its highlight when the row is visible.
3. Enter a missing or out-of-scope path. Check that the field shows the error, keeps the text for editing, and preserves the selected item. Choose **Browse → Select file** and cancel, then open it again and pick `資料\内部.txt`. Verify that the new selection expands its ancestors and is highlighted. Also try **Browse → Select folder**.
4. Use **Add tag** on `資料`, select `内部.txt`, and check the inherited chip's color, legend, and source. Remove the tag from `資料` and save the file's recovery fingerprint. Open another archive and verify the previous selection, rows, and path draft clear.

## Explorer quick-tag checks

Use the [separate test catalog build](#build-with-a-separate-test-catalog) and the [per-user registration command](../README.md#tag-from-file-explorer). Use the resulting debug executable for registration during the test.

1. Close the main app. In Windows 10 File Explorer, right-click one mixed-language file in the disposable archive and choose **Tag with Tag Drive…**. Check the item name and path and the focused **Tag** field. Enter a tag using Japanese or Chinese IME. Confirm the IME candidate first, then press **Enter** again to save. Reopen the popup and check the existing tag chip. Confirming the same tag twice should leave one assignment.
2. Right-click a folder and tag it. Open the archive in the main app and search for each quick tag. The folder tag should match the folder and all accessible descendants. Try the Explorer command again while the main app is open on another directory and verify that its scope and selection stay in place.
3. On an untracked item, enter a draft and press **Esc**, then repeat with **Cancel** and the window close button. The draft should never appear in a search. Check that a blank tag cannot submit. If an item is replaced while the popup is open, submitting should show an error and keep the typed tag available.
4. Select a folder and several files, including a child and an item that already has the tag. Confirm that one popup shows the selection count and one tag field. After saving, verify that the child inherits the tag from the selected folder and every selected item has the tag. Repeat with long mixed-language paths whose combined length exceeds 2,000 characters.
5. Open a batch and replace or remove one of its items before confirming. The draft should remain in the popup and the catalog should have no new assignments from that attempt. Test cancellation, then rerun the registration helper with a different test executable path and open that build from Explorer. Run the helper with `-Disable` and verify that the command disappears.

## Quick-tag mounted results

1. In a fresh media fixture with the original filenames, give both copies of `電影 Film.mp4` the explicit tag `collision`. Mount `+collision -shortlist`. From the mounted root, use **Tag with Tag Drive…** on `電影 Film (2).mp4`. Confirm that the popup shows the original filename and path for the second copy. Add `shortlist`.
2. Search for `+shortlist` in the source archive and check that it finds the second copy. The mounted drive should still contain both copies. Remount the original query and verify that the tagged copy disappears. Compare the source files with the fixture manifest.
3. Give `日本映画` a folder tag and mount it. Quick-tag an inherited-only file, then tag a projected folder and one of its children together. The folder tag should cover the source subtree, including children hidden by the query. The drive root cannot be tagged, and opening a projected folder as an archive shows a message to open the source folder.

When trying these workflows on your own archive, note which actions feel slow or surprising in ordinary use.

## Verification result

The records below describe the original direct-tag version. Use the functional steps above to review inherited tags.

On 2026-12-04, the Windows debug build passed this fixture with Explorer, WinFsp, and FFplay. The player clock advanced during playback, jumped forward to about 25 seconds and back to about 11 seconds, and continued after both seeks. The mounted write failed, both manifest comparisons passed, and normal exit released the drive letter.

The redesigned frontend passed the same workflow. Additional checks covered picker cancellation, tag removal, recursive apply, fingerprinting, keyboard history controls, accessible names, and Japanese and Chinese composition through the Windows WebView. The test changed archive scope while a drive was mounted, verified the original scope stayed visible, then remounted in the new scope. WebView emulation exercised 1040 × 700, 800 × 600, and the smaller viewport at 125% scaling, with light, dark, and forced-colors rendering.

Search assistance passed three separate Windows checks. The isolated picker produced the expected matches with all three groups. The linked build preserved unfinished text, refreshed counts after tag edits and archive switches, and retained history and mounting. The autocomplete build replaced a term in the middle of a query, handled quoted names and Japanese and Chinese WebView composition, and executed one search after a separate Enter. The result mounted in Explorer, played and sought in FFplay, and released its drive letter on exit. The source manifest matched after the run.

The archive item picker passed in the Windows debug build. The 10,000-photo preview rendered at most 20 rows across the sampled scroll positions. The integrated picker rendered 15 rows when the pasted path revealed the last photo in the 1040 × 700 viewport. A stacked layout at 125% scaling kept the tree bounded. The smoke run verified tree, path, and both native Browse choices, cancellation, stale rows, branch failure and retry, and an old listing deliberately held until after the archive switch. It also verified tagging, recursive apply, fingerprinting, search history, Explorer, and playback with seeking. A separate run repeated the collision, read-only mount, rename, source manifest, and drive release checks with the new picker.

The original single-item quick tag passed on Windows 10 build 19045. The Shell reported the per-user verb for single files and folders, omitted it from the multi-selection verbs, launched the updated executable after re-registration, and removed it after disabling registration. The popup saved mixed-language tags, displayed existing tags as read-only chips, and kept long tag lists scrollable. WebView composition and keyboard checks verified that a composition Enter kept the popup open. Tests covered canceling without creating a database, preserving a draft across a locked-database retry, same-volume rename, replacement rejection, and a separate main archive window.

Batch quick tagging passed on Windows 10 build 19045. The Shell handed off nine files and one folder with mixed-language names and more than 2,000 combined path characters. One popup showed all ten items by count. Confirming a tag already assigned to one item left exactly ten assignments. Reopening one item showed its existing tag, and canceling the group left the assignments unchanged. A catalog test verified rollback when one member became unavailable.

Mounted quick tagging passed in separate desktop and popup processes on Windows 10 build 19045. A suffixed file resolved to the second original and displayed its existing tags. A batch added a tag to that file and a projected folder, and a new query found both originals. The mounted listing and source bytes stayed intact until remount. The popup rejected the virtual root, and the workspace declined a projected folder as an archive.
