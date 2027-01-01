# Build and validate a local-only kit from the current tested stage.
param([string]$InstallRoot,[string]$CurrentHash,[switch]$Remember,[switch]$StageOnly)
$ErrorActionPreference='Stop'
if($StageOnly -and ($Remember -or $InstallRoot -or $CurrentHash)){throw 'StageOnly cannot install or bind'}
$root=Split-Path $PSScriptRoot
$win=Join-Path $root 'Windows'
$stage=(Get-Content -LiteralPath "$win/target/candidate.txt" -Raw).Trim()
if((Split-Path $stage) -ne "$win\target" -or (Split-Path $stage -Leaf) -notmatch '^kit-[a-f0-9]{32}$'){throw 'Expected the local staging directory'}
$app=Join-Path $stage 'Sable Canvas'
$hash=(Get-FileHash -LiteralPath "$app/Sable Canvas.exe").Hash
if($hash -ne (Get-FileHash -LiteralPath "$win/target/release/sable.exe").Hash){throw 'Re-stage the current build'}
$log=Get-Content -LiteralPath "$win/test-results/candidate.log"
if($log[0] -notlike "* $hash *" -or $log[-1] -ne 'PASS candidate end-to-end'){throw 'Run the candidate test first'}
$zip=Join-Path $stage 'Sable-Canvas-Windows-x64.zip'
if(!(Test-Path -LiteralPath $zip)){
    [IO.Compression.ZipFile]::CreateFromDirectory($app,$zip,[IO.Compression.CompressionLevel]::Optimal,$true)
}
pwsh -NoProfile -File "$win/qa/UseCanvas.ps1" -Packed
if ($LASTEXITCODE){throw 'Extracted build failed testing'}
$check=Get-Content -LiteralPath "$win/test-results/package.log"
if($check[0] -notlike "* $hash *" -or $check[-1] -ne 'PASS package end-to-end'){throw 'Incomplete package verification'}
$unit=Get-Content -LiteralPath "$win/target/unit-local.log"
$counts=@($unit|ForEach-Object {if($_ -match 'test result: ok\. (\d+) passed; 0 failed;'){[int]$Matches[1]}})
if(($counts |Measure-Object -Sum).Sum -lt 207 -or ($unit -match '^test result: FAILED')) {throw 'Unit tests incomplete'}
foreach ($name in 'presses_use_the_same_bits_as_moves_and_have_distinct_releases',
                   'a_new_press_or_an_unheld_move_cancels_a_stale_drag') {
    if ($unit -notcontains "test runtime::input::pointer::tests::$name ... ok") {throw "Missing pointer test $name"}
}
foreach ($test in 'dock::tests::dock_has_a_click_threshold_cancel_band_and_bounded_scroll',
                   'dock::tests::moving_whole_panes_preserves_hidden_members_history_and_other_spaces',
                   'dock::tests::middle_of_a_title_selects_the_same_destination_from_both_directions',
                   'stack::tests::old_session_can_load_without_any_stack_data',
                   'stack::tests::save_uses_positions_and_restore_ignores_duplicates_cycles_and_cross_space_members',
                   'stack::tests::switching_a_child_changes_only_its_pane_and_held_tabs_remain_grouped',
                   'stack::tests::deep_stack_rejects_a_loop_without_recursion_or_changing_immediate_parents',
                   'target::tests::native_clicks_and_resizers_agree_at_every_fractional_dpi_edge',
                   'video::tests::automatic_controls_respect_user_choice_and_document_lifetime',
                   'video::tests::a_new_document_drops_the_temporary_control_choice') {
    if ($unit -notcontains "test state::canvas::$test ... ok") {throw "Missing Canvas test $test"}
}
foreach ($name in 'social_sites_match_on_first_run_without_a_network_or_history_source',
                   'a_single_x_stays_visible_with_a_full_archive_and_a_prior_search',
                   'popular_roots_preserve_real_tab_identity_and_distinct_destinations',
                   'optional_source_defaults_on_for_old_profiles_and_can_be_disabled_separately') {
    if ($unit -notcontains "test state::suggest::tests::popular::$name ... ok") {throw "Missing catalog test $name"}
}
foreach($case in 'six-actions','six','tabs','motion','canvas','address','finder','game','play','panes-actions','panes','incognito','windows','groups-actions','groups','overlay','glass','play-glass'){
    $last=Get-Content -LiteralPath "$win/test-results/$case.log" -Tail 1
    if($last -notmatch '999 PASS'){throw "Unconfirmed $case"}
}
$canvas=Get-Content -LiteralPath "$win/test-results/canvas.log"
$address=Get-Content -LiteralPath "$win/test-results/address.log"
foreach ($step in 'TSF list alone triggers matches with no start message and an empty address field',
                  'Match Facebook before the TSF candidate is committed',
                  'Update the uncommitted preview to X without a visit',
                  'Turn off only popular sites while keeping personal suggestions',
                  'Turn popular sites back on without changing visits',
                  'Change only the candidate list, without an editor change',
                  'Click the preview result without committing the IME text',
                  'Switch back to the empty editor with no stale composition',
                  'Locate the Windows default browser button without invoking it'){
    if (!($address -match [regex]::Escape($step))) {throw "Missing address check $step"}
}
if($canvas -notcontains 'divider highlight=true native_hint=true' -or
    !($canvas -match 'correct_address=true page_received_press=false keyboard_focus=true') -or
    !($canvas -match 'active page received second click=true')){
    throw 'Unconfirmed divider hover or web content activation'
}
if((Get-Content -LiteralPath "$win/test-results/game.log") -notcontains 'Default Play is windowed and resizable after first navigation'){
    throw 'Unconfirmed Play startup'
}
foreach($result in 'Default Play stays windowed after navigation','The standalone Play window really resizes',
                   'A target blank link opens a tab in the same pane','Back visits native history before the opener',
                   'Back at the first entry returns to the opening tab','Forward returns to the same live child',
                   'Nested window open stays in one stack','Script close returns to its own opener in the same pane',
                   'Dragging a title within its strip reorders just the tabs','Escape cancels tearing off a tab',
                   'Dragging down creates a neighbouring pane','Escape cancels dragging a bottom title',
                   'Dragging a bottom title changes pane order and keeps focus','Split, move and merge do not reload either page',
                   'Hold over the right dock arrow to move a stack to the last slot',
                   'Hold over the left arrow to move the stack back to the first slot',
                   'An unfocused bottom title moves without stealing selection',
                   'Restart remembers the dock order, stack and active page',
                   'Reordering a playing pane keeps focus on the original video',
                   'Click without a drag still switches panes',
                   'Drop near the middle of the right name to occupy that slot',
                   'Drop near the middle of the left name to occupy that slot',
                   'A locked session keeps its original on-disk order',
                   'After a temporary read lock the latest order is saved without a reload',
                   'Mouse Back returns to the saved opener after moving the entire pane',
                   'Mouse Forward reuses the restored child',
                   'Only the selected tab is restored from a saved stack','The hidden member stays asleep on restart',
                   'The close corner of an inactive title only activates its pane',
                   'Native video button pauses the selected HTML video','Native video button resumes playback',
                   'Native volume down is local and leaves the muted video muted','Native volume up returns to 100 percent',
                   'Inactive video buttons cannot change playback',
                   'A visible video enables controls without a site rule','Hidden controls stay hidden on reselect',
                   'Escape reaches an open web dialog',
                   'Captured drag delivers move and release outside the first pane',
                   'A drag does not activate or release on the adjacent pane',
                   'Scroll reaches only the focused document',
                   'The activation press and release stay out of the document',
                   'A drag delivered to another child returns to its original control',
                   'A cancelled drag releases capture without a synthetic click',
                   'The next genuine click works after cancellation',
                   'A fresh click cancels a missing dock release without reordering',
                   'An unheld move abandons an interrupted dock gesture',
                   'A direct page press after interrupted chrome input only changes focus',
                   'Only the second page press operates the newly focused control',
                   'Moving and resizing the host preserves responsive controls and both documents',
                   'Trusted text input reaches the focused web form',
                   'Reselecting a focused title preserves the unsent form and page',
                   'Canvas can select another pane while the current page is busy',
                   'The neighboring document responds before the busy page resumes',
                   'The recovered page accepts its next click without losing the document',
                   'A floating panel shields the trailing preview from its child notification',
                   'A queued click on a covered preview cannot switch panes',
                   'The panel still accepts its own button without switching panes',
                   'The same point selects the preview after the panel closes',
                   'An exposed part of the preview remains selectable beside an open panel',
                   'An inactive player did not receive the activating click','Focused player receives mouse movement and reveals controls',
                   'The focused play button pauses a real video','The same play button resumes video',
                   'Volume changes on the selected player','The focused player enters HTML full screen',
                   'Volume remains usable after leaving full screen','Play still works after a live resize',
                   'Player controls work at the new position without reloading',
                   'A new profile matches the fb alias','Tab completes facebook.com without navigation',
                   'A single x opens suggestions without any visits','Tab completes x.com without navigation',
                   'The former name of X matches without a visit','A local Chinese alias matches without a visit',
                   'Popular drafts create no visits or renderer data','Top field completes Facebook over a live page',
                   'Incognito omits popular sites','Disabled suggestions suppress X',
                   'Popular sites opt-out persists across startup',
                   'Personal suggestions still work with popular sites off',
                   'The separate opt-out preserves the original visit list',
                   'Manual F11 enters full screen','F11 returns to a resizable Play window',
                   'Manual F11 leaves the next Play launch windowed','An explicit full-screen startup choice takes effect',
                   'Play has no address history','Passive restore leaves local visits empty and the menu closed',
                   'Chinese title shows an imported result without Enter','Escape keeps the draft and makes no page request',
                   'Saved history is searchable after a restart','Down and Enter select history over a different typed URL',
                   'Plain Enter opens the typed URL','Incognito keeps regular history byte-for-byte unchanged',
                   'Following an ordinary in-page link records one successful visit',
                   'Sensitive redirect chains leave recent addresses unchanged',
                   'Suggestion switches Canvas tabs without reloading the page','Canvas preview and switch create no visits',
                   'Disabled suggestions create no visits','A previous search matches decoded Chinese query text',
                   'Unsubmitted home drafts leave address history unchanged',
                   'Starting composition preserves the existing URL matches',
                   'IME Down and Enter do not navigate before confirmation',
                   'Ending composition alone does not create a visit',
                   'Private composition cannot expose regular history',
                   'Disabled suggestions also suppress IME previews',
                   'Chinese preedit shows local matches before a commit',
                   'The matching list updates during the same composition',
                   'Unmatched preedit clears stale suggestions before commit'){
    if($log -notcontains "PASS $result" -or $check -notcontains "PASS $result"){throw "Missing release check $result"}
}
# The archive is the portable distribution. An install is optional and
# always targets the existing App directory. A checkout has no bound path.
& "$PSScriptRoot/Source.ps1" -OutputDirectory $stage
$binding=Join-Path $root '.install.local.json'
$bound=$false
if(!$StageOnly -and !$InstallRoot -and (Test-Path -LiteralPath $binding)) {
    if($CurrentHash -or $Remember){throw 'Supply an explicit installation before replacing the local binding'}
    $config=Get-Content -LiteralPath $binding -Raw|ConvertFrom-Json
    $InstallRoot=$config.root
    $CurrentHash=$config.binary
    $bound=$true
}
if(!$InstallRoot) {
    if($Remember -or $CurrentHash){throw 'No installation selected'}
    "PASS staged release at $stage"
    return
}
if(![IO.Path]::IsPathFullyQualified($InstallRoot) -or $CurrentHash -notmatch '^[a-f0-9]{64}$') {
    throw 'Expected an absolute installation root and the previously verified binary SHA-256'
}
$InstallRoot=(Get-Item -LiteralPath $InstallRoot -Force).FullName
$installer=Join-Path $PSScriptRoot 'Update.ps1'
$install=@{InstallRoot=$InstallRoot;Stage=$stage;CurrentHash=$CurrentHash}
& $installer @install -CheckOnly
if($CurrentHash -ne $hash) {
    # On a bound installation the verified prior archive is available
    # locally. Rehearse this exact upgrade on the inactive test desktop.
    $prior=Join-Path $InstallRoot 'Sable-Canvas-Windows-x64.zip'
    $indexPath=Join-Path $InstallRoot 'Artifact-checksums.txt'
    if((Test-Path -LiteralPath $prior) -and (Test-Path -LiteralPath $indexPath)) {
        $row=@(Get-Content -LiteralPath $indexPath | Where-Object {$_ -match '^[0-9a-f]{64}  Sable-Canvas-Windows-x64\.zip$'})
        if($row.Count -ne 1){throw 'Previous package is not recorded'}
        $priorHash=$row[0].Substring(0,64)
        pwsh -NoProfile -File "$win/qa/UseCanvas.ps1" -UpdateFrom $prior -PreviousZipHash $priorHash -PreviousBinaryHash $CurrentHash
        if($LASTEXITCODE){throw 'Update rehearsal failed. The current installation was left in place.'}
    }
    $updateLog=Get-Content -LiteralPath "$win/test-results/update.log"
    if($updateLog[0] -notlike "* $hash *" -or $updateLog[-1] -ne 'PASS update end-to-end' -or
        $updateLog -notcontains "PASS previous binary $CurrentHash" -or
        $updateLog -notcontains 'PASS Preflight leaves the destination unchanged' -or
        $updateLog -notcontains 'PASS The same running process accepts clicks after replacing its executable' -or
        $updateLog -notcontains 'PASS Rollback restores the previous package byte for byte') {
        throw 'Run the isolated update test with the matching previous release first'
    }
}
& $installer @install
if((Get-FileHash -LiteralPath "$InstallRoot/App/Sable Canvas.exe").Hash -ne $hash){throw 'Unexpected installed executable'}
if($bound -or $Remember) {
    $pending="$binding.$([guid]::NewGuid().ToString('N')).tmp"
    @{root=$InstallRoot;binary=$hash}|ConvertTo-Json|Set-Content -LiteralPath $pending -Encoding utf8NoBOM
    [IO.File]::Move($pending,$binding,$true)
}
"PASS verified in-place release at $InstallRoot\App"
