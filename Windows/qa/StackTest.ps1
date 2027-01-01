# Release-only checks called from UseCanvas.ps1. All pages, sessions, events
# and profiles belong to the disposable loopback server and test desktop.
function Set-TestPages([int[]]$Ids,[bool]$Pair=$false){
    New-Item -ItemType Directory -Path $state -Force|Out-Null
    $open=@($Ids | ForEach-Object {@{space=0;group='Main';title="Fixture $_";url="$($pages.Origin)page-$_"}})
    $data=@{open=$open;active=0;saved=@();canvas=@{'0'=@{enabled=$true;pair=$Pair;left=0}}}
    $data|ConvertTo-Json -Depth 8|Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    @{version=1;disabled=$true;hidden=@();recent=@()}|ConvertTo-Json|Set-Content -LiteralPath "$state/AddressHistory.json" -Encoding utf8NoBOM
}
function Open-TestCanvas {
    Start-Candidate
    $lab.ResizeClient([int](1000*$lab.Zoom))
    Start-Sleep -Milliseconds 380
}
function Test-Player {
    Set-TestPages @(85,84) $true
    Open-TestCanvas
    Wait-Condition 'Muted synthetic HTML video is playing in the second pane' {$pages.Signal('playing') -eq 1} 20
    $lab.AuxiliaryPlayer($true)
    $lab.AuxiliaryPlayer($false)
    Start-Sleep -Milliseconds 290
    Confirm-Result ((Read-Session).active -eq 0 -and $pages.Signal('auxclick') -eq 0 -and
        $pages.Signal('contextmenu') -eq 0 -and $pages.Signal('hover') -eq 0) 'Hover, middle and right buttons stay out of inactive web content'
    $lab.Player(.58,$true)
    Wait-Condition 'First click on a player selects that pane' {(Read-Session).active -eq 1}
    Start-Sleep -Milliseconds 300
    Confirm-Result ($pages.Signal('paused') -eq 0) 'An inactive player did not receive the activating click'
    $lab.Player(.74,$false)
    Wait-Condition 'Focused player receives mouse movement and reveals controls' {$pages.Signal('hover') -ge 1}
    Save-Client 'Player'
    $lab.FastFollowup()
    Wait-Condition 'A fast second click pauses without accidental full screen' {
        $pages.Signal('paused') -eq 1 -and $pages.Signal('dblclick') -eq 0
    }
    $lab.Player(.58,$true)
    Wait-Condition 'A third normal click resumes playback' {$pages.Signal('playing') -eq 2}
    Save-Client 'VideoAuto'
    $lab.TapChrome(800,69)
    Wait-Condition 'A visible video enables controls without a site rule' {$pages.Signal('paused') -eq 2}
    $lab.TapChrome(800,69)
    Wait-Condition 'Automatic controls resume the selected video' {$pages.Signal('playing') -eq 3}
    $lab.TapChrome(869,26)
    Wait-Condition 'Open the focused tab volume panel' {$lab.HasSuggestions()}
    Start-Sleep -Milliseconds 180
    Save-Client 'VideoMenu'
    $lab.ToggleVideoBar()
    Wait-Condition 'Hide automatically detected controls for this document' {!$lab.HasSuggestions()}
    Start-Sleep -Milliseconds 230
    $lab.TapChrome(800,69)
    Start-Sleep -Milliseconds 220
    Confirm-Result ($pages.Signal('paused') -eq 2) 'Hidden controls stay hidden on reselect'
    $lab.TapChrome(869,26)
    Wait-Condition 'Reopen the volume panel for an explicit choice' {$lab.HasSuggestions()}
    Start-Sleep -Milliseconds 180
    $lab.ToggleVideoBar()
    Wait-Condition 'Show the native video bar for this tab' {!$lab.HasSuggestions()}
    Start-Sleep -Milliseconds 255
    Save-Client 'VideoBar'
    $lab.TapChrome(800,69)
    Wait-Condition 'Native video button pauses the selected HTML video' {$pages.Signal('paused') -eq 3}
    $lab.TapChrome(800,69)
    Wait-Condition 'Native video button resumes playback' {$pages.Signal('playing') -eq 4}
    $lab.TapChrome(828,69)
    Wait-Condition 'Native volume down is local and leaves the muted video muted' {
        $pages.Signal('volume90') -eq 1 -and $pages.Signal('audible') -eq 0
    }
    $lab.TapChrome(884,69)
    Wait-Condition 'Native volume up returns to 100 percent' {$pages.Signal('volume100') -ge 1}
    $silent=$pages.Signal('silent')
    $lab.TapChrome(856,69)
    Wait-Condition 'The mute button changes only the silent test stream' {$pages.Signal('audible') -eq 1}
    $lab.TapChrome(856,69)
    Wait-Condition 'Mute can be toggled back on' {$pages.Signal('silent') -gt $silent}
    $lab.TapChrome(476,69)
    Wait-Condition 'The close corner of an inactive title only activates its pane' {
        $s=Read-Session;$s.active -eq 0 -and $s.open.Count -eq 2
    }
    $lab.TapChrome(800,69)
    Wait-Condition 'Inactive video buttons cannot change playback' {
        $s=Read-Session;$s.active -eq 1 -and $pages.Signal('paused') -eq 3
    }
    $lab.TapChrome(869,26)
    Wait-Condition 'Reopen the volume panel after switching focus' {$lab.HasSuggestions()}
    # The child HWND becomes visible before WM_PAINT registers its controls.
    Start-Sleep -Milliseconds 200
    Save-Client 'VideoHide'
    $lab.ToggleVideoBar()
    Wait-Condition 'The video bar can be hidden again' {!$lab.HasSuggestions()}
    $lab.Player(.58,$true)
    Wait-Condition 'The focused play button pauses a real video' {$pages.Signal('paused') -eq 4}
    $lab.Player(.58,$true)
    Wait-Condition 'The same play button resumes video' {$pages.Signal('playing') -eq 5}
    $lab.Player(.76,$true)
    Wait-Condition 'Volume changes on the selected player' {$pages.Signal('volume35') -eq 1}
    $lab.Player(.93,$true)
    Wait-Condition 'The focused player enters HTML full screen' {$pages.Signal('fullscreen') -eq 1}
    Wait-Condition 'Exiting video full screen restores the window' {$pages.Signal('windowed') -eq 1}
    Start-Sleep -Milliseconds 400
    $lab.Player(.76,$true)
    Wait-Condition 'Volume remains usable after leaving full screen' {$pages.Signal('volume90') -eq 2}
    $lab.DragGrip($true,110)
    Start-Sleep -Milliseconds 350
    $lab.Player(.68,$true)
    Wait-Condition 'Play still works after a live resize' {$pages.Signal('paused') -eq 5}
    $lab.Player(.68,$true)
    Wait-Condition 'Resize preserves the same video instance' {$pages.Signal('playing') -eq 6 -and $pages.Loads('page-84') -eq 1}
    $lab.DragChrome(605,-28,316,-28,140,$false)
    Wait-Condition 'Reordering a playing pane keeps focus on the original video' {
        $s=Read-Session
        $s.active -eq 0 -and $s.open[0].url.EndsWith('/page-84')
    }
    Start-Sleep -Milliseconds 340
    $lab.Player(.1,$true)
    Wait-Condition 'Player controls work at the new position without reloading' {$pages.Signal('paused') -eq 6 -and $pages.Loads('page-84') -eq 1}
    $lab.CloseApp()
}
function Test-Input {
    $pages.InputPage=[IO.File]::ReadAllText("$root/tests/input.html")
    Set-TestPages @(87,88) $true
    Open-TestCanvas
    Wait-Condition 'Both modal fixtures are ready' {$pages.Signal('87-ready') -eq 1 -and $pages.Signal('88-ready') -eq 1} 20
    $lab.TapBody(.24,$true)
    Wait-Condition 'Trusted input reaches the selected dialog' {$pages.Signal('87-click') -eq 1}
    $lab.PageEscape(.24)
    Wait-Condition 'Escape reaches an open web dialog' {
        $pages.Signal('87-escape') -eq 1 -and $pages.Signal('87-closed') -eq 1 -and $pages.Signal('87-reopened') -eq 1
    }
    $leaves=$pages.Signal('87-mouseleave')
    $lab.DragControl(.24,.74)
    Wait-Condition 'Captured drag delivers move and release outside the first pane' {
        $pages.Signal('87-outside') -eq 1 -and $pages.Signal('87-down') -eq 2 -and
        $pages.Signal('87-pointerup') -eq 2 -and $pages.Signal('87-docmouseup') -eq 2 -and
        $pages.Signal('87-lostpointercapture') -eq 2 -and $pages.Signal('87-mouseleave') -gt $leaves
    }
    Confirm-Result ((Read-Session).active -eq 0 -and $pages.Signal('88-down') -eq 0 -and
        $pages.Signal('88-docpointerup') -eq 0) 'A drag does not activate or release on the adjacent pane'
    $lab.WheelPage(.74)
    $lab.WheelPage(.24)
    Wait-Condition 'Scroll reaches only the focused document' {$pages.Signal('87-wheel') -ge 1 -and $pages.Signal('88-wheel') -eq 0}
    $lab.TapBody(.74,$true)
    Wait-Condition 'The next click selects the adjacent pane' {(Read-Session).active -eq 1}
    Start-Sleep -Milliseconds 240
    Confirm-Result ($pages.Signal('88-down') -eq 0 -and $pages.Signal('88-docmouseup') -eq 0) 'The activation press and release stay out of the document'
    $lab.TapBody(.74,$true)
    Wait-Condition 'A normal click works immediately after activation' {$pages.Signal('88-click') -eq 1}
    # Now let the OS target change to the child under each point.
    $lab.DragControl(.74,.20,$false,$true)
    Wait-Condition 'A drag delivered to another child returns to its original control' {
        $pages.Signal('88-down') -eq 2 -and $pages.Signal('88-pointerup') -eq 2 -and
        $pages.Signal('88-docmouseup') -eq 2 -and $pages.Signal('88-outside') -eq 1 -and
        $pages.Signal('88-lostpointercapture') -eq 2 -and $pages.Signal('88-click') -eq 2 -and
        $pages.Signal('87-docmouseup') -eq 2 -and (Read-Session).active -eq 1
    }
    # Read the completed previous gesture before injecting the next one.
    # The fixture reports mouseup, lostpointercapture and click separately.
    $before=$pages.Signal('88-click')
    $lab.DragControl(.74,.21,$true)
    $lab.HoverPane(.74,.50)
    Wait-Condition 'A cancelled drag releases capture without a synthetic click' {
        $pages.Signal('88-down') -eq 3 -and $pages.Signal('88-lostpointercapture') -eq 3 -and
        $pages.Signal('88-docmouseup') -eq 2 -and $pages.Signal('88-click') -eq $before
    }
    $lab.TapBody(.74,$true)
    Wait-Condition 'The next genuine click works after cancellation' {$pages.Signal('88-click') -eq $before+1}
    $lab.InterruptDock(605,316,$false)
    $lab.TapChrome(394,-28)
    Wait-Condition 'A fresh click cancels a missing dock release without reordering' {
        $s=Read-Session
        $s.active -eq 0 -and $s.open[0].url.EndsWith('/page-87')
    }
    $lab.InterruptDock(394,605,$true)
    $lab.TapChrome(605,-28)
    Wait-Condition 'An unheld move abandons an interrupted dock gesture' {
        $s=Read-Session
        $s.active -eq 1 -and $s.open[1].url.EndsWith('/page-88')
    }
    $left=$pages.Signal('87-click')
    $lab.InterruptDock(605,394,$false)
    $lab.TapBody(.24,$true)
    Wait-Condition 'A direct page press after interrupted chrome input only changes focus' {
        $s=Read-Session
        $s.active -eq 0 -and $s.open[0].url.EndsWith('/page-87') -and $pages.Signal('87-click') -eq $left
    }
    Start-Sleep -Milliseconds 220
    $lab.TapBody(.24,$true)
    Wait-Condition 'Only the second page press operates the newly focused control' {
        $pages.Signal('87-click') -eq $left+1 -and $pages.Signal('87-pointerup') -eq 3
    }
    $lab.TapChrome(605,-28)
    Wait-Condition 'The original pane can be reselected after the interrupted gesture' {(Read-Session).active -eq 1}
    $lab.MoveFixture()
    $lab.ResizeClient([int](1050*$lab.Zoom))
    Start-Sleep -Milliseconds 300
    $before=$pages.Signal('88-click')
    $lab.TapBody(.74,$true)
    Wait-Condition 'Moving and resizing the host preserves responsive controls and both documents' {
        $pages.Signal('88-click') -eq $before+1 -and $pages.Loads('page-87') -eq 1 -and $pages.Loads('page-88') -eq 1
    }
    $lab.EnterTestDraft(.74)
    Wait-Condition 'Trusted text input reaches the focused web form' {$pages.Signal('88-typed') -eq 1}
    $lab.TapChrome(632,-28)
    Start-Sleep -Milliseconds 260
    $lab.TapBody(.74,$true)
    Wait-Condition 'Reselecting a focused title preserves the unsent form and page' {
        $pages.Signal('88-retained') -eq 1 -and $pages.Loads('page-88') -eq 1
    }
    Save-Client 'Input'
    $lab.CloseApp()
    Test-BusyPage
    Test-Overlay
}
function Test-Overlay {
    Set-TestPages @(70,71,72,73)
    $s=Read-Session
    $s.active=3
    $s|ConvertTo-Json -Depth 8|Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    Open-TestCanvas
    Wait-Condition 'The fourth page has a wraparound preview of the first' {
        (Read-Session).active -eq 3 -and $pages.Loads('page-70') -ge 1 -and $pages.Loads('page-73') -ge 1
    } 20
    $press=$lab.CapturePreviewPress()
    $lab.TapChrome(869,26)
    Wait-Condition 'A floating panel is open above the preview' {$lab.HasSuggestions()}
    Start-Sleep -Milliseconds 280
    $lab.NotifyUnderPopup($true)
    Start-Sleep -Milliseconds 400
    Confirm-Result ((Read-Session).active -eq 3 -and $lab.HasSuggestions()) 'A floating panel shields the trailing preview from its child notification'
    $press.Invoke()
    Start-Sleep -Milliseconds 350
    Confirm-Result ((Read-Session).active -eq 3 -and $lab.HasSuggestions()) 'A queued click on a covered preview cannot switch panes'
    $lab.ToggleVideoBar()
    Wait-Condition 'The panel still accepts its own button without switching panes' {
        !$lab.HasSuggestions() -and (Read-Session).active -eq 3
    }
    Start-Sleep -Milliseconds 300
    $lab.NotifyUnderPopup($false)
    Wait-Condition 'The same point selects the preview after the panel closes' {(Read-Session).active -eq 0}
    Start-Sleep -Milliseconds 350
    $lab.TapChrome(869,26)
    Wait-Condition 'A second panel opens above the following preview' {$lab.HasSuggestions()}
    Start-Sleep -Milliseconds 240
    $lab.NotifyUnderPopup($false,$true)
    Wait-Condition 'An exposed part of the preview remains selectable beside an open panel' {
        (Read-Session).active -eq 1 -and !$lab.HasSuggestions()
    }
    $lab.CloseApp()
}
function Test-BusyPage {
    $pages.InputPage=[IO.File]::ReadAllText("$root/tests/input.html")
    $neighbor=$pages.Signal('88-ready')
    Set-TestPages @(89,88) $true
    Open-TestCanvas
    Wait-Condition 'Both pages are ready for the responsiveness test' {
        $pages.Signal('89-ready') -eq 1 -and $pages.Signal('88-ready') -gt $neighbor
    } 20
    $lab.TapBody(.24,$true)
    try {
        Wait-Condition 'The loopback document is waiting on its own main thread' {$pages.Signal('waiting') -eq 1}
        $lab.TapChrome(605,-28)
        Wait-Condition 'Canvas can select another pane while the current page is busy' {
            (Read-Session).active -eq 1 -and !$pages.Signal('expired') -and !$pages.Signal('89-resumed')
        } 5
        $clicks=$pages.Signal('88-click')
        $lab.TapBody(.74,$true)
        Wait-Condition 'The neighboring document responds before the busy page resumes' {
            $pages.Signal('88-click') -gt $clicks -and !$pages.Signal('expired') -and !$pages.Signal('89-resumed')
        } 3
    } finally {
        $pages.ResumeTestPage()
    }
    Wait-Condition 'The delayed page resumes without a reload' {$pages.Signal('89-resumed') -eq 1}
    $lab.TapChrome(394,-28)
    Wait-Condition 'Select the delayed pane again' {(Read-Session).active -eq 0}
    $lab.TapBody(.24,$true)
    Wait-Condition 'The recovered page accepts its next click without losing the document' {
        $pages.Signal('89-click') -eq 2 -and $pages.Loads('page-89') -eq 1
    }
    $lab.CloseApp()
}
function Test-Stack {
    Set-TestPages @(80)
    Open-TestCanvas
    Wait-Condition 'A single directory page starts on Canvas' {$pages.Loads('page-80') -eq 1} 20
    Start-Sleep -Milliseconds 350
    $lab.TapBody(.45,$true)
    Wait-Condition 'A target blank link opens a tab in the same pane' {
        $s=Read-Session
        $s.open.Count -eq 2 -and $s.active -eq 1 -and $s.stacks.Count -eq 1 -and
        ($s.stacks[0].tabs -join ',') -eq '0,1' -and $s.stacks[0].active -eq 1 -and $pages.Signal('opener') -eq 1
    } 20
    Start-Sleep -Milliseconds 400
    Save-Client 'Stack'
    $lab.TapBody(.22,$true)
    Wait-Condition 'A native in-page link changes the location' {$pages.Signal('detail') -eq 1}
    $lab.TapChrome(146,26)
    Wait-Condition 'Back visits native history before the opener' {$pages.Signal('root') -eq 1 -and (Read-Session).active -eq 1}
    $lab.TapChrome(146,26)
    Wait-Condition 'Back at the first entry returns to the opening tab' {(Read-Session).active -eq 0}
    $lab.TapChrome(181,26)
    Wait-Condition 'Forward returns to the same live child' {(Read-Session).active -eq 1 -and $pages.Loads('page-81') -eq 1}
    $lab.TapChrome(181,26)
    Wait-Condition 'Forward within the child restores its fragment' {$pages.Signal('detail') -eq 2}
    $lab.TapBody(.78,$true)
    Wait-Condition 'Nested window open stays in one stack' {
        $s=Read-Session
        $s.active -eq 2 -and $s.stacks[0].tabs.Count -eq 3 -and $pages.Loads('page-82') -eq 1
    } 20
    Start-Sleep -Milliseconds 420
    Save-Client 'ThreeTabs'
    $lab.TapBody(.52,$true)
    Wait-Condition 'Script close returns to its own opener in the same pane' {$s=Read-Session;$s.open.Count -eq 2 -and $s.active -eq 1}
    $lab.TapChrome(92,69)
    Wait-Condition 'The first title tab restores the directory' {(Read-Session).active -eq 0}
    $lab.TapChrome(336,69)
    Wait-Condition 'Selecting the second title tab reuses both pages' {
        (Read-Session).active -eq 1 -and $pages.Loads('page-80') -eq 1 -and $pages.Loads('page-81') -eq 1
    }
    $lab.DragChrome(336,69,165,69,130,$false)
    Wait-Condition 'Dragging a title within its strip reorders just the tabs' {
        $s=Read-Session;($s.stacks[0].tabs -join ',') -eq '1,0' -and $s.active -eq 1
    }
    $lab.DragChrome(90,69,90,239,100,$true)
    Start-Sleep -Milliseconds 300
    Confirm-Result ((Read-Session).stacks[0].tabs.Count -eq 2) 'Escape cancels tearing off a tab'
    $lab.DragChrome(90,69,90,239,100,$false)
    Wait-Condition 'Dragging down creates a neighbouring pane' {
        $s=Read-Session;$s.stacks.Count -eq 0 -and $s.canvas['0'].pair -and $s.active -eq 1
    }
    Start-Sleep -Milliseconds 350
    Save-Client 'Titles'
    $lab.DragChrome(605,-28,315,-28,130,$true)
    Start-Sleep -Milliseconds 250
    Confirm-Result ((Read-Session).open[0].url.EndsWith('/page-80')) 'Escape cancels dragging a bottom title'
    $lab.DragChrome(605,-28,378,-28,130,$false)
    Wait-Condition 'Dragging a bottom title changes pane order and keeps focus' {
        $s=Read-Session;$s.active -eq 0 -and $s.open[0].url.Contains('page-81') -and $s.open[1].url.EndsWith('/page-80')
    }
    # Hold a read-only handle which prevents atomic replacement during the drop.
    # The timer must save the new order without any follow-up clicks.
    $lock=[IO.File]::Open("$state/Session.json",[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite)
    try{
        $lab.DragChrome(373,-28,610,-28,140,$false)
        Start-Sleep -Milliseconds 230
        Confirm-Result ((Read-Session).active -eq 0) 'A locked session keeps its original on-disk order'
    }finally{$lock.Dispose()}
    Wait-Condition 'Drop near the middle of the right name to occupy that slot' {
        $s=Read-Session;$s.active -eq 1 -and $s.open[1].url.Contains('page-81')
    }
    Confirm-Result ($pages.Loads('page-80') -eq 1 -and $pages.Loads('page-81') -eq 1) 'After a temporary read lock the latest order is saved without a reload'
    $lab.DragChrome(616,-28,382,-28,140,$false)
    Wait-Condition 'Drop near the middle of the left name to occupy that slot' {
        $s=Read-Session;$s.active -eq 0 -and $s.open[0].url.Contains('page-81')
    }
    Start-Sleep -Milliseconds 280
    $lab.DragChrome(97,69,762,262,120,$false)
    Wait-Condition 'Dropping a title on another pane joins the target stack' {
        $s=Read-Session;$s.active -eq 1 -and $s.stacks[0].tabs.Count -eq 2 -and $s.open[1].url.Contains('page-81')
    }
    Confirm-Result ($pages.Loads('page-80') -eq 1 -and $pages.Loads('page-81') -eq 1) 'Split, move and merge do not reload either page'
    $lab.CloseApp()
    Open-TestCanvas
    Wait-Condition 'Only the selected tab is restored from a saved stack' {
        $s=Read-Session;$s.active -eq 1 -and $s.stacks[0].tabs.Count -eq 2 -and $pages.Loads('page-81') -eq 2
    } 20
    Start-Sleep -Milliseconds 430
    Confirm-Result ($pages.Loads('page-80') -eq 1) 'The hidden member stays asleep on restart'
    $lab.TapChrome(952,69)
    Wait-Condition 'The plus on a title creates a blank tab inside the pane' {
        $s=Read-Session;$s.open.Count -eq 3 -and $s.stacks[0].tabs.Count -eq 3 -and $s.open[$s.active].url -eq ''
    }
    $lab.CloseApp()
    Test-Dock
}
function Test-Dock {
    Set-TestPages @(90,91,92,93,94,95,96,97,98,99)
    $s=Read-Session
    $s.stacks=@(@{space=0;tabs=@(0,1);active=0;parents=,@(1,0)})
    $s|ConvertTo-Json -Depth 8|Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    Open-TestCanvas
    Wait-Condition 'Nine panes start with one two-tab stack' {
        $s=Read-Session;$s.stacks.Count -eq 1 -and $pages.Loads('page-90') -eq 1
    } 20
    Start-Sleep -Milliseconds 560
    $lab.DragChrome(268,-28,782,-28,1950,$false)
    Wait-Condition 'Hold over the right dock arrow to move a stack to the last slot' {
        $s=Read-Session;$s.active -eq 8 -and $s.open[8].url.EndsWith('/page-90') -and
            ($s.stacks[0].tabs -join ',') -eq '8,9' -and ($s.stacks[0].parents[0] -join ',') -eq '9,8'
    }
    Start-Sleep -Milliseconds 400
    Save-Client 'LongDock'
    $lab.DragChrome(268,-28,535,-28,120,$false)
    Wait-Condition 'An unfocused bottom title moves without stealing selection' {
        $s=Read-Session;$s.active -eq 8 -and $s.open[6].url.EndsWith('/page-96')
    }
    $lab.CloseApp()
    Open-TestCanvas
    Wait-Condition 'Restart remembers the dock order, stack and active page' {
        $s=Read-Session;$s.active -eq 8 -and $s.open[6].url.EndsWith('/page-96') -and
            $s.open[8].url.EndsWith('/page-90') -and $pages.Loads('page-90') -eq 2 -and
            ($s.stacks[0].tabs -join ',') -eq '8,9'
    } 20
    $lab.DragChrome(706,-28,202,-28,1950,$false)
    Wait-Condition 'Hold over the left arrow to move the stack back to the first slot' {
        $s=Read-Session;$s.active -eq 0 -and $s.open[0].url.EndsWith('/page-90') -and
        ($s.stacks[0].tabs -join ',') -eq '0,1' -and $pages.Loads('page-91') -eq 0
    }
    $lab.TapChrome(471,69)
    Wait-Condition 'Selecting the hidden child loads it once after restart' {
        $s=Read-Session;$s.active -eq 1 -and $pages.Loads('page-91') -eq 1
    } 20
    Start-Sleep -Milliseconds 360
    $lab.HistoryButton($false)
    Wait-Condition 'Mouse Back returns to the saved opener after moving the entire pane' {(Read-Session).active -eq 0}
    $lab.HistoryButton($true)
    Wait-Condition 'Mouse Forward reuses the restored child' {
        (Read-Session).active -eq 1 -and $pages.Loads('page-91') -eq 1
    }
    $lab.TapChrome(391,-28)
    Wait-Condition 'Click without a drag still switches panes' {(Read-Session).active -eq 2}
    $lab.CloseApp()
}
