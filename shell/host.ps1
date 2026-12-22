Remove-Module -Name PSReadLine -ErrorAction Ignore
$null = New-Module -Name OmegaTerm -ScriptBlock {
    $script:secret = $env:OMEGATERM_SECRET
    $script:folder = $env:OMEGATERM_FOLDER
    $script:pipeName = $env:OMEGATERM_PIPE
    Remove-Item -Path Env:OMEGATERM_SECRET, Env:OMEGATERM_FOLDER, Env:OMEGATERM_PIPE -ErrorAction Ignore

    $script:ErrorActionPreference = 'Continue'
    $script:connectionLimit = 5000
    $script:completionLimit = 200
    $script:tipLimit = 80
    $script:escape = [string][char]27
    $script:bell = [string][char]7
    $script:foregroundCodes = @{
        Black = 30; DarkRed = 31; DarkGreen = 32; DarkYellow = 33; DarkBlue = 34; DarkMagenta = 35; DarkCyan = 36; Gray = 37
        DarkGray = 90; Red = 91; Green = 92; Yellow = 93; Blue = 94; Magenta = 95; Cyan = 96; White = 97
    }
    $script:coreModules = 'Microsoft.PowerShell.Core', 'Microsoft.PowerShell.Management', 'Microsoft.PowerShell.Utility'
    $script:exitCode = 0
    $script:ownPrompt = $null
    $script:knownNames = $null
    $script:knownModuleCount = -1
    $script:cmdletNames = @()

    function Connect-Engine {
        $utf8 = New-Object System.Text.UTF8Encoding $false
        $pipe = New-Object System.IO.Pipes.NamedPipeClientStream '.', $script:pipeName, 'InOut'
        $pipe.Connect($script:connectionLimit)
        $script:requests = New-Object System.IO.StreamReader $pipe, $utf8
        $script:answers = New-Object System.IO.StreamWriter $pipe, $utf8
        $script:answers.AutoFlush = $true
    }

    function Send-Answer($answer) {
        $script:answers.WriteLine((ConvertTo-Json -Compress -Depth 4 -InputObject $answer))
    }

    function Send-Message([string]$content) {
        [Console]::Write("$script:escape]9278;$script:secret;$content$script:bell")
    }

    function Update-CmdletNames {
        $moduleCount = @(Get-Module).Count
        if ($moduleCount -eq $script:knownModuleCount) { return }
        $script:knownModuleCount = $moduleCount
        $core = Get-Command -Module $script:coreModules -CommandType Cmdlet, Function -ErrorAction Ignore
        $imported = Get-Command -ListImported -CommandType Cmdlet -ErrorAction Ignore
        $script:cmdletNames = @($core) + @($imported) | Where-Object { $_ } | ForEach-Object { $_.Name }
    }

    function Get-VariableTable {
        $variables = @{}
        foreach ($variable in [Environment]::GetEnvironmentVariables().GetEnumerator()) {
            $variables[[string]$variable.Key] = [string]$variable.Value
        }
        $variables
    }

    function Send-Names {
        Update-CmdletNames
        $aliases = @(Get-ChildItem -Path Alias:) | ForEach-Object { $_.Name }
        $functions = @(Get-ChildItem -Path Function:) | Where-Object { $_.ScriptBlock.Module.Name -ne 'OmegaTerm' } | ForEach-Object { $_.Name }
        $commands = @($script:cmdletNames) + @($aliases) + @($functions) | Sort-Object -Unique
        $variables = Get-VariableTable
        $values = $variables.GetEnumerator() | Sort-Object -Property Name | ForEach-Object { "$($_.Name)=$($_.Value)" }
        $names = (@($commands) + @($values)) -join "`n"
        if ($names -ceq $script:knownNames) { return }
        $script:knownNames = $names
        Send-Answer @{ kind = 'names'; commands = @($commands); variables = $variables }
    }

    function Test-Unfinished([string]$text) {
        $tokens = $null
        $mistakes = $null
        $null = [System.Management.Automation.Language.Parser]::ParseInput($text, [ref]$tokens, [ref]$mistakes)
        @($mistakes | Where-Object { $_.IncompleteInput }).Count -gt 0
    }

    function Get-Tip([string]$tip) {
        $line = [string]($tip -split "`r?`n" | Where-Object { $_.Trim() } | Select-Object -First 1)
        if ($line.Length -le $script:tipLimit) { return $line }
        $line.Substring(0, $script:tipLimit)
    }

    function Send-Completions($request) {
        $answer = @{ kind = 'completions'; number = $request.number; start = 0; length = 0; items = @() }
        try {
            $found = TabExpansion2 -inputScript $request.text -cursorColumn $request.cursor
            $choices = @($found.CompletionMatches | Select-Object -First $script:completionLimit)
            $answer.items = @($choices | ForEach-Object { @{ text = $_.CompletionText; tip = Get-Tip $_.ToolTip } })
            $answer.start = [Math]::Max(0, $found.ReplacementIndex)
            $answer.length = [Math]::Max(0, $found.ReplacementLength)
        }
        catch {
            $answer.items = @()
        }
        Send-Answer $answer
    }

    function ConvertTo-ColouredText($record) {
        $message = $record.MessageData
        if ($message -isnot [System.Management.Automation.HostInformationMessage]) { return [string]$record }
        $text = [string]$message.Message
        if ($null -ne $message.ForegroundColor) {
            $code = $script:foregroundCodes[[string]$message.ForegroundColor]
            $text = "$script:escape[${code}m$text$script:escape[39m"
        }
        if ($message.NoNewLine) { return $text }
        "$text`r`n"
    }

    function Get-OwnPrompt {
        if (-not (Test-Path -LiteralPath (Join-Path $script:folder 'shell-prompt'))) { return '' }
        if ($null -eq $script:ownPrompt) { return '' }
        $savedExitCode = $global:LASTEXITCODE
        try {
            $parts = & $script:ownPrompt 6>&1 | ForEach-Object {
                if ($_ -is [System.Management.Automation.InformationRecord]) { return ConvertTo-ColouredText $_ }
                [string]$_
            }
            return -join $parts
        }
        catch {
            return ''
        }
        finally {
            $global:LASTEXITCODE = $savedExitCode
        }
    }

    function Get-FolderPath {
        $location = Get-Location
        if ($location.Provider.Name -eq 'FileSystem') { return $location.ProviderPath }
        $location.Path
    }

    function Send-Ready {
        $location = [uri]::EscapeDataString((Get-FolderPath))
        $prompt = [uri]::EscapeDataString((Get-OwnPrompt))
        Send-Message "ready;$script:exitCode;$location;$prompt"
    }

    function Get-ExitCode([bool]$hasSucceeded) {
        if ($hasSucceeded) { return 0 }
        if ($global:LASTEXITCODE) { return $global:LASTEXITCODE }
        1
    }

    function Install-Prompt {
        $current = Get-Item -Path function:prompt -ErrorAction Ignore
        if ($current -and $current.ScriptBlock.ToString() -eq $script:hiddenPrompt.ToString()) { return }
        if ($current) { $script:ownPrompt = $current.ScriptBlock }
        Set-Item -Path function:global:prompt -Value $script:hiddenPrompt
    }

    function Read-Command {
        $Host.UI.RawUI.FlushInputBuffer()
        Install-Prompt
        Send-Ready
        Send-Names
        while ($null -ne ($line = $script:requests.ReadLine())) {
            $request = ConvertFrom-Json $line
            if ($request.kind -eq 'complete') { Send-Completions $request; continue }
            if ($request.kind -eq 'clear') { [Console]::Clear(); continue }
            if (Test-Unfinished $request.text) { Send-Answer @{ kind = 'unfinished' }; continue }
            $Host.UI.Write($request.painted)
            Send-Message 'running'
            return $request.text
        }
        'exit'
    }

    $script:hiddenPrompt = {
        $script:exitCode = Get-ExitCode $?
        if ([Console]::CursorLeft -gt 0) { [Console]::WriteLine() }
        "`r"
    }

    Connect-Engine
    Install-Prompt
    Set-Item -Path function:global:PSConsoleHostReadLine -Value { Read-Command }
    Export-ModuleMember
}
