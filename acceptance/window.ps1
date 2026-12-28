param([string]$Binary)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility --disable-background-networking'
$p = Start-Process -FilePath $Binary -PassThru
try {
 $until = [DateTime]::UtcNow.AddSeconds(40)
 $names=@()
 do {
    Start-Sleep -Milliseconds 400
    $p.Refresh()
    if ($p.HasExited) { throw "Early exit $($p.ExitCode)" }
    if ($p.MainWindowHandle -eq 0) {continue}
    $root=[Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
    $all=$root.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
    $names=@(foreach($a in $all){if($a.Current.Name){$a.Current.Name}})
    if (($names -join ' ') -match 'Versio') {break}
 } while ([DateTime]::UtcNow -lt $until)
 $names | ConvertTo-Json -Compress
 if (!$p.CloseMainWindow() -or !$p.WaitForExit(8000)) {throw 'Close failed'}
 exit $p.ExitCode
} finally {
 if (!$p.HasExited) {$p.Kill()}
}
