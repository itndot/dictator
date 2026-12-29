# Windows smoke test.
#   1. full pipeline from a file (tray + overlay are created, recognition runs, text is printed instead of pasted);
#   2. SendInput paste into a WinForms text box (needs an interactive desktop; reported honestly if the runner has none).
param([string]$Exe, [string]$Models, [string]$Audio, [string]$Art)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Art | Out-Null
$env:DICTATOR_MODELS = $Models
$out = Join-Path $Art 'pipeline-stdout.txt'
$err = Join-Path $Art 'pipeline-stderr.txt'

Write-Host '== 1. pipeline from file'
$p = Start-Process -FilePath $Exe -ArgumentList '--input-file', $Audio, '--lang', 'ru', '--auto-dictate', '--insert', 'stdout', '--exit-after', '--allow-multiple', '--stderr-log', '--hold-ms', '1500' `
  -RedirectStandardOutput $out -RedirectStandardError $err -PassThru -NoNewWindow
if (-not $p.WaitForExit(120000)) { $p.Kill(); Write-Host 'FAIL: timeout'; exit 1 }
$text = (Get-Content -Raw -Encoding utf8 $out)
Write-Host "exit code $($p.ExitCode); stdout: $text"
Get-Content -Encoding utf8 $err | Select-Object -First 20
if ($p.ExitCode -ne 0) { Write-Host 'FAIL: non-zero exit'; exit 1 }
$low = $text.ToLower()
foreach ($w in 'привет', 'нужно', 'логи') { if (-not $low.Contains($w)) { Write-Host "FAIL: missing word $w"; exit 1 } }
if (-not (Select-String -Path $err -Pattern 'model ready' -Quiet)) { Write-Host 'FAIL: model not loaded'; exit 1 }
Write-Host 'PIPELINE OK'

Write-Host '== 2. SendInput paste into a text box'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$form = New-Object System.Windows.Forms.Form
$form.Text = 'DictatorSink'; $form.Width = 700; $form.Height = 260; $form.StartPosition = 'Manual'; $form.Left = 50; $form.Top = 50; $form.TopMost = $true
$tb = New-Object System.Windows.Forms.TextBox
$tb.Multiline = $true; $tb.Dock = 'Fill'; $tb.Font = New-Object System.Drawing.Font('Segoe UI', 12)
$form.Controls.Add($tb)
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Fg { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, int flags, int extra); }
'@
$form.Add_Shown({ $state.t0 = Get-Date; [Fg]::keybd_event(0x12, 0, 0, 0); [Fg]::keybd_event(0x12, 0, 2, 0); $form.Activate(); [void][Fg]::SetForegroundWindow($form.Handle); $tb.Focus(); Write-Host "form handle $($form.Handle.ToInt64()) foreground $([Fg]::GetForegroundWindow().ToInt64())" })
$state = @{ proc = $null; started = $false; t0 = Get-Date; probed = $false }
$state.keys = New-Object System.Collections.ArrayList
$tb.Add_KeyDown({ param($s, $e) [void]$state.keys.Add("$($e.KeyCode)/ctrl=$($e.Control)") })
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 500
$timer.Add_Tick({
  if (-not $state.probed -and ((Get-Date) - $state.t0).TotalSeconds -gt 1) {
    $state.probed = $true
    # does synthetic keyboard input reach this window at all on this runner?
    [System.Windows.Forms.SendKeys]::SendWait('x')
    Write-Host "probe: after SendKeys the text box contains [$($tb.Text)]"
    $tb.Clear()
    Set-Clipboard -Value 'probe-paste'
    [System.Windows.Forms.SendKeys]::SendWait('^v')
    Write-Host "probe: after SendKeys ^v the text box contains [$($tb.Text)]"
    $tb.Clear()
    # same keystroke, but injected by dictator.exe (separate process) with SendInput
    $pp = Start-Process -FilePath $Exe -ArgumentList '--press-paste', '--stderr-log', '--allow-multiple' -PassThru -RedirectStandardError (Join-Path $Art 'press-paste-stderr.txt')
    [void]$pp.WaitForExit(5000)
    Start-Sleep -Milliseconds 700
    Write-Host "probe: after dictator --press-paste (exit $($pp.ExitCode)) the text box contains [$($tb.Text)]"
    $tb.Clear()
  }
  if (-not $state.started -and ((Get-Date) - $state.t0).TotalSeconds -gt 2) {
    $state.started = $true
    $env:DICTATOR_MODELS = $Models
    $state.proc = Start-Process -FilePath $Exe -ArgumentList '--input-file', $Audio, '--lang', 'ru', '--auto-dictate', '--exit-after', '--allow-multiple', '--stderr-log', '--no-sound', '--hold-ms', '1500' -PassThru -RedirectStandardError (Join-Path $Art 'paste-stderr.txt')
  }
  if ($state.started -and ((Get-Date) - $state.t0).TotalSeconds -gt 30) { $form.Close() }
  if (-not $state.logged -and $state.started) { $state.logged = $true; Write-Host "before dictation: foreground $([Fg]::GetForegroundWindow().ToInt64()) form $($form.Handle.ToInt64())" }
  if ($tb.Text.Length -gt 20) {
    try { $bmp = New-Object System.Drawing.Bitmap([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width, [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Height)
      $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size); $bmp.Save((Join-Path $Art 'screen-windows.png')) } catch {}
    $form.Close()
  }
})
$timer.Start()
[void]$form.ShowDialog()
$got = $tb.Text
Write-Host "keys seen by the text box: $($state.keys -join ', ')"
Write-Host "text box contains: $got"
Set-Content -Encoding utf8 (Join-Path $Art 'paste-textbox.txt') $got
try { $clip = Get-Clipboard -Raw; Write-Host "clipboard after: [$clip]" } catch { Write-Host "clipboard read failed: $_" }
if ($state.proc -and -not $state.proc.HasExited) { Stop-Process -Id $state.proc.Id -Force }
if ($got.ToLower().Contains('привет')) { Write-Host 'PASTE OK' } else { Write-Host 'PASTE NOT VERIFIED (no interactive desktop or focus was not granted)'; exit 3 }
