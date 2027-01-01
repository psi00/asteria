# Swaps in a freshly built Erbium.dll as soon as the game is not running, then verifies it.
# The DLL is loaded by the host process, so it can only be replaced while nothing holds it.
param(
    [string]$Source = "C:\Users\James\projects\asteria-bugs\src\dlls\erbium\x64\Release\Erbium.dll",
    [string]$Target = "C:\Users\James\projects\asteria\runtime\dlls\Erbium.dll",
    [string]$Marker = "BlueprintOnInteract"
)
$ErrorActionPreference = "Stop"
$markerPath = Join-Path (Split-Path $Source) ("installed-" + $Marker + ".txt")
for ($i = 0; $i -lt 3600; $i++) {
    $busy = Get-Process FortniteClient-Win64-Shipping -ErrorAction SilentlyContinue
    if (-not $busy) {
        try {
            Copy-Item $Source $Target -Force
            $bytes = [System.IO.File]::ReadAllBytes($Target)
            $text  = [System.Text.Encoding]::ASCII.GetString($bytes)
            $has   = if ($text -match [regex]::Escape($Marker)) { "present" } else { "MISSING" }
            $stamp = (Get-Date).ToString("HH:mm:ss")
            "$stamp installed $Target from $Source ($Marker $has)" | Set-Content (Join-Path (Split-Path $Target) "install-log.txt") -Append
            exit 0
        } catch {
            Start-Sleep -Seconds 2
            continue
        }
    }
    Start-Sleep -Seconds 2
}
exit 1
