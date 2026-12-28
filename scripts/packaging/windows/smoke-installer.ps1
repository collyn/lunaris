# Runs the Windows installer silently with some of its choices and checks what
# is there after each (scripts/packaging/agent-installer.nsi, /PURPOSE and
# /UPDATE). For CI's throwaway computers only: it installs and removes Lunaris.
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path $Installer).Path
$app = "$env:ProgramFiles\Lunaris Agent"
$server = "$env:ProgramFiles\Lunaris Server"

function Install([string]$Arguments) {
    Write-Host "==> $Arguments"
    $p = Start-Process $exe -ArgumentList $Arguments -PassThru
    if (-not $p.WaitForExit(240000)) { throw "$Arguments did not end" }
    if ($p.ExitCode -ne 0) { throw "$Arguments ended with $($p.ExitCode)" }
}
function Check([string]$What, [bool]$Is, [bool]$Wanted) {
    if ($Is -ne $Wanted) { throw "${What}: $Is, not $Wanted" }
    Write-Host "    ${What}: $Is"
}
function State([bool]$Viewer, [bool]$Agent, [bool]$Server) {
    Check 'the app' (Test-Path "$app\lunaris-client.exe") $Viewer
    Check 'the agent service' ([bool](Get-Service LunarisAgentService -ErrorAction SilentlyContinue)) $Agent
    Check 'the server service' ([bool](Get-Service LunarisServer -ErrorAction SilentlyContinue)) $Server
}

Install '/S /PURPOSE=control'
State $true $false $false
Install '/S /UPDATE'
State $true $false $false
Install '/S /PURPOSE=server-only'
State $false $false $true
$process = (Get-CimInstance Win32_Service -Filter "Name='LunarisServer'").ProcessId
Start-Sleep -Seconds 20
Check 'the server still runs' ($process -ne 0 -and (Get-CimInstance Win32_Service -Filter "Name='LunarisServer'").ProcessId -eq $process) $true
$setup = Invoke-RestMethod 'http://127.0.0.1:8090/api/setup'
Check 'the server waits for its administrator' $setup.needed $true

# Uninstalling the app leaves the server; the server keeps its data.
Start-Process "$app\uninstall.exe" -ArgumentList '/S', "_?=$app" -Wait
Check 'the server service after the app went' ([bool](Get-Service LunarisServer -ErrorAction SilentlyContinue)) $true
Start-Process "$server\uninstall.exe" -ArgumentList '/S', "_?=$server" -Wait
Check 'the server service at the end' ([bool](Get-Service LunarisServer -ErrorAction SilentlyContinue)) $false
Check 'the data of the server' (Test-Path "$env:ProgramData\Lunaris\Server\lunaris.db") $true
Write-Host 'The installer works.'
