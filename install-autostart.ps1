#Requires -Version 5.1
param(
    [string]$ExePath = "$PSScriptRoot\target\release\pegalica-rpc-app.exe",
    [switch]$Remove
)

$taskName = "PegalicaRpcBridge"

if ($Remove) {
    Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue
    Write-Host "Auto-start Pegalica RPC désactivé."
    exit 0
}

if (-not (Test-Path $ExePath)) {
    Write-Error "Binaire introuvable: $ExePath. Lancez d'abord: .\build-rpc.bat"
    exit 1
}

$action = New-ScheduledTaskAction -Execute $ExePath -WorkingDirectory (Split-Path $ExePath)
$trigger = New-ScheduledTaskTrigger -AtLogOn
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
Register-ScheduledTask -TaskName $taskName -Action $action -Trigger $trigger -Settings $settings -Force | Out-Null
Write-Host "Auto-start activé pour $ExePath (tâche planifiée: $taskName)"
