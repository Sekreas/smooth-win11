. .\lib.ps1
$csc="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
& $csc /nologo /target:winexe /define:ALPHA /out:Alpha.exe /r:System.Windows.Forms.dll,System.Drawing.dll win.cs
& $csc /nologo /target:winexe /out:Beta.exe /r:System.Windows.Forms.dll,System.Drawing.dll win.cs
try{ Set-DisplayResolution -Width 1600 -Height 900 -Force }catch{ "no resolution: $_" }
& $csc /nologo /target:winexe /out:Tray.exe /r:System.Windows.Forms.dll,System.Drawing.dll tray.cs
& $csc /nologo /target:winexe /out:Discord.exe /r:System.Windows.Forms.dll,System.Drawing.dll discord.cs
$env:SMOOTH_HOME="$pwd\home"; mkdir home | Out-Null
@"
[general]
welcomed = true
updates = false
[look]
theme = "dark"
glass = "wallpaper"
tint = 0.95
corners = 60.0
accent = "glass"
[bar]
order = ["apps", "pill"]
left = []
right = ["tray", "ai", "status", "show-desktop"]
locked = true
hide = "covered"
backing = "halves"
distance = 0.0
several = "show"
previews = "always"
magnify = true
growth = 1.4
start_button = "squares"
tray_arrow = true
[status]
calendar = true
[alerts]
card = "bottom-right"
only_ours = true
clear_read = true
"@ | Out-File -Encoding ascii home\config.toml
$tits="Alpha 1","Alpha 2","Beta 1"
Get-Process WindowsTerminal,conhost -EA SilentlyContinue | ?{$_.MainWindowHandle -ne 0} | %{ [U]::ShowWindow($_.MainWindowHandle,6)|Out-Null }
Start-Process .\Tray.exe; Start-Process .\Beta.exe '"Beta 1"'; Start-Sleep 2; Start-Process .\Alpha.exe '"Alpha 1"'; Start-Sleep 2; Start-Process .\Alpha.exe '"Alpha 2"'; Start-Sleep 3
State windows; Shot windows



Get-Process WindowsTerminal,conhost -EA SilentlyContinue | ?{$_.MainWindowHandle -ne 0} | %{ [U]::ShowWindow($_.MainWindowHandle,6)|Out-Null }
"<title>Edge page</title><body style='background:#225;color:#fff;margin:0'><div style='position:fixed;bottom:0;left:0;right:0;background:#c33;padding:6px'>BOTTOM OF THE PAGE</div>Hello</body>" | Out-File -Encoding ascii page.html
function Front($t){ [U]::SetForegroundWindow((Win $t))|Out-Null; Start-Sleep -m 1200 }
function Edge-State($l){ $p=Get-Process msedge -EA SilentlyContinue | ?{$_.MainWindowHandle -ne 0} | select -First 1; if($p){ Write-Host "   EDGE $l $([U]::Seen($p.MainWindowHandle)) '$($p.MainWindowTitle)'" } }
Start-Process .\smooth.exe; Start-Sleep 12
[U]::ShowWindow((Win "Beta 1"),3)|Out-Null; Front "Beta 1"; State "only maximised"; Shot only-max
Front "Alpha 1"; Keys 0x5B,0x25; Start-Sleep 2; Keys 0x1B; Start-Sleep 2; State "half opened"; Shot half-over-max
Front "Beta 1"; State "maximised in front"; Shot max-front
foreach($i in 1..4){ Front "Alpha 1"; Front "Beta 1" }; State "switched 4x"
[U]::ShowWindow((Win "Alpha 1"),6)|Out-Null; Start-Sleep 2; State "half minimised"; Shot half-gone
[U]::ShowWindow((Win "Alpha 1"),9)|Out-Null; Start-Sleep 2; State "half restored"
Start-Process msedge "--no-first-run --start-maximized --user-data-dir=$pwd\edge file:///$($pwd -replace '\\','/')/page.html"; Start-Sleep 9; Edge-State "maximised, half behind"; Shot edge
Front "Alpha 1"; Edge-State "behind"; Shot edge-behind
$eh=(Get-Process msedge | ?{$_.MainWindowHandle -ne 0} | select -First 1).MainWindowHandle
foreach($k in 1..3){ [U]::SetForegroundWindow($eh)|Out-Null; Start-Sleep 1; Front "Alpha 1" }; [U]::SetForegroundWindow($eh)|Out-Null; Start-Sleep 1; Edge-State "switched 3x"
Keys 0x7A; Start-Sleep 3; Edge-State "F11"; Shot f11; Keys 0x7A; Start-Sleep 3; Edge-State "F11 off"; Shot f11off
[U]::ShowWindow((Win "Alpha 1"),6)|Out-Null; Start-Sleep 2; Edge-State "half minimised"; Shot edge-alone
[U]::ShowWindow((Win "Alpha 1"),9)|Out-Null; Start-Sleep 2; Edge-State "half restored"
.\smooth.exe --quit; Start-Sleep 4; Edge-State quit; Shot edge-quit
Start-Process .\smooth.exe; Start-Sleep 12; Edge-State "started again"
$m=Get-Process smooth | sort WorkingSet64 -Descending | select -First 1; Stop-Process -Id $m.Id -Force; Start-Sleep 6; Edge-State crashed; State crashed
Get-Process msedge | Stop-Process -Force
