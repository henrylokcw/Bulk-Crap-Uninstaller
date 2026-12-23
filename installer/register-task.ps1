param(
    [Parameter(Mandatory = $true)]
    [string]$ExePath,
    [Parameter(Mandatory = $true)]
    [string]$WorkDir
)

$ErrorActionPreference = 'Stop'

try {
    $userId = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
    if ([string]::IsNullOrWhiteSpace($userId)) {
        $userId = "$env:USERDOMAIN\$env:USERNAME"
    }

    $action = New-ScheduledTaskAction `
        -Execute $ExePath `
        -Argument '--no-elevate' `
        -WorkingDirectory $WorkDir

    $principal = New-ScheduledTaskPrincipal `
        -UserId $userId `
        -LogonType Interactive `
        -RunLevel Highest

    $settings = New-ScheduledTaskSettingsSet `
        -AllowStartIfOnBatteries `
        -DontStopIfGoingOnBatteries `
        -StartWhenAvailable `
        -ExecutionTimeLimit ([TimeSpan]::Zero) `
        -MultipleInstances Parallel `
        -Compatibility Win8

    Register-ScheduledTask `
        -TaskPath '\EasyUninstaller\' `
        -TaskName 'LaunchElevated' `
        -Action $action `
        -Principal $principal `
        -Settings $settings `
        -Description 'Launches EasyUninstaller with administrator privileges without repeating UAC prompts.' `
        -Force | Out-Null

    # Grant Authenticated Users Read + Execute on both the folder and task so
    # non-elevated split-token launches can trigger schtasks /Run cleanly.
    $scheduler = New-Object -ComObject 'Schedule.Service'
    $scheduler.Connect()

    $folder = $scheduler.GetFolder('\EasyUninstaller')
    $folderSd = $folder.GetSecurityDescriptor(4)
    if ($folderSd -notmatch 'GRGX;;;AU') {
        $folderSd = $folderSd -replace '^(D:[^\(]*)', '$1(A;;GRGX;;;AU)'
        $folder.SetSecurityDescriptor($folderSd, 0)
    }

    $task = $folder.GetTask('LaunchElevated')
    $taskSd = $task.GetSecurityDescriptor(4)
    if ($taskSd -notmatch 'GRGX;;;AU') {
        $taskSd = $taskSd -replace '^(D:[^\(]*)', '$1(A;;GRGX;;;AU)'
        $task.SetSecurityDescriptor($taskSd, 0)
    }
} catch {
    Write-Warning "Failed to register elevated launch task: $_"
    exit 0
}
