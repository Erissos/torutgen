param([Parameter(Mandatory=$true)][int]$ProcessId)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$window = [System.Windows.Automation.AutomationElement]::FromHandle((Get-Process -Id $ProcessId).MainWindowHandle)
if ($null -eq $window) { throw 'Native Studio window unavailable' }
$nodes = @()
for ($attempt = 0; $attempt -lt 20; $attempt++) {
    $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $nodes = @($all | ForEach-Object { [pscustomobject]@{name=$_.Current.Name;role=$_.Current.ControlType.ProgrammaticName;enabled=$_.Current.IsEnabled;keyboard_focusable=$_.Current.IsKeyboardFocusable;offscreen=$_.Current.IsOffscreen;bounds=@{x=$_.Current.BoundingRectangle.X;y=$_.Current.BoundingRectangle.Y;width=$_.Current.BoundingRectangle.Width;height=$_.Current.BoundingRectangle.Height}} })
    if (@($nodes | Where-Object { ($_.name -like '*Kaydet*' -or $_.name -eq 'Stop') }).Count -gt 0 -and $nodes.Count -gt 20) { break }
    Start-Sleep -Milliseconds 50
}
if ($nodes.Count -le 20 -or @($nodes | Where-Object { ($_.name -like '*Kaydet*' -or $_.name -eq 'Stop') }).Count -eq 0) { throw 'Expected native save/play controls absent' }
[pscustomobject]@{passed=$true;method='Read-only Windows UI Automation; no focus/actions/input sent';count=$nodes.Count;nodes=$nodes} | ConvertTo-Json -Depth 5 -Compress
