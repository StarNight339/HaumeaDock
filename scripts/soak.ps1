<#
.SYNOPSIS
  Long-running leak check for HaumeaDock (plan.md §10.3: "run 8 hours → RAM and GDI don't grow").

.DESCRIPTION
  Samples the running haumea-dock process every -IntervalSec seconds and writes a CSV:
  working set, private bytes, GDI objects, USER objects, handle count, CPU seconds.
  With -Churn, it also opens and closes Character Map each sample, to exercise
  window events, icon loading and reconcile.

  At the end it prints first/last/max values and the drift. A GDI or USER count that
  keeps climbing means a handle leak (see plan.md §9.4 "RAM/GDI เพิ่มขึ้นเรื่อยๆ").

.EXAMPLE
  # Start the dock first (release build), then:
  powershell -ExecutionPolicy Bypass -File scripts\soak.ps1 -Hours 8 -Churn
#>
param(
    [double]$Hours = 8,
    [int]$IntervalSec = 60,
    [switch]$Churn,
    [string]$Csv = "soak-$(Get-Date -Format yyyyMMdd-HHmm).csv"
)

Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Gui {
  [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr process, uint flags);
}
"@

$dock = Get-Process haumea-dock -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $dock) { Write-Error "haumea-dock is not running. Start it first."; exit 1 }
Write-Host "Watching haumea-dock (pid $($dock.Id)) for $Hours h, every $IntervalSec s → $Csv"

"time,working_set_mb,private_mb,gdi,user,handles,cpu_s" | Set-Content $Csv
$end = (Get-Date).AddHours($Hours)
$rows = @()
while ((Get-Date) -lt $end) {
    if ($Churn) {
        $cm = Start-Process charmap.exe -PassThru
        Start-Sleep -Seconds 2
        Stop-Process -Id $cm.Id -Force -ErrorAction SilentlyContinue
    }
    $dock.Refresh()
    if ($dock.HasExited) { Write-Error "haumea-dock exited (code $($dock.ExitCode))"; break }
    $row = [pscustomobject]@{
        time       = (Get-Date).ToString("s")
        ws         = [math]::Round($dock.WorkingSet64 / 1MB, 1)
        priv       = [math]::Round($dock.PrivateMemorySize64 / 1MB, 1)
        gdi        = [Gui]::GetGuiResources($dock.Handle, 0)
        user       = [Gui]::GetGuiResources($dock.Handle, 1)
        handles    = $dock.HandleCount
        cpu        = [math]::Round($dock.TotalProcessorTime.TotalSeconds, 1)
    }
    $rows += $row
    "$($row.time),$($row.ws),$($row.priv),$($row.gdi),$($row.user),$($row.handles),$($row.cpu)" | Add-Content $Csv
    Write-Host ("{0}  ws {1} MB  private {2} MB  gdi {3}  user {4}  handles {5}" -f $row.time, $row.ws, $row.priv, $row.gdi, $row.user, $row.handles)
    Start-Sleep -Seconds $IntervalSec
}

if ($rows.Count -ge 2) {
    $first = $rows[0]; $last = $rows[-1]
    Write-Host "`nSummary ($($rows.Count) samples):"
    foreach ($k in "ws", "priv", "gdi", "user", "handles") {
        $max = ($rows | Measure-Object -Property $k -Maximum).Maximum
        Write-Host ("  {0,-8} first {1,8}  last {2,8}  max {3,8}  drift {4,8}" -f $k, $first.$k, $last.$k, $max, ($last.$k - $first.$k))
    }
}
