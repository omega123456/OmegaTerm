$script:sshOptionsWithValue = 'BbcDEeFIiJLlmOopPQRSWw'
$script:sshOptionsWithoutLogin = 'GOQVNWfns'
$script:sshNumberLength = 16
$script:capturingParents = @(
    'AssignmentStatementAst', 'ParenExpressionAst', 'SubExpressionAst', 'ArrayExpressionAst'
    'ScriptBlockExpressionAst', 'FunctionDefinitionAst'
)
$script:plainDestinations = @()
$script:endsWithSsh = $false
$script:hasTypedList = $false

function Read-SshOption([string]$option) {
    $letters = $option.Substring(1)
    for ($position = 0; $position -lt $letters.Length; $position++) {
        if ($script:sshOptionsWithValue.IndexOf($letters[$position]) -lt 0) { continue }
        $needsNextWord = $position -eq $letters.Length - 1
        return @{ letters = $letters.Substring(0, $position + 1); needsNextWord = $needsNextWord }
    }
    @{ letters = $letters; needsNextWord = $false }
}

function Read-SshArguments([string[]]$words) {
    $letters = ''
    $plainWords = @()
    $takesOptions = $true
    $isValue = $false
    foreach ($word in $words) {
        if ($isValue) { $isValue = $false; continue }
        if ($takesOptions -and $word -ceq '--') { $takesOptions = $false; continue }
        $isOption = $takesOptions -and $word -like '-?*'
        if (-not $isOption) { $plainWords += $word; continue }
        $option = Read-SshOption $word
        $letters += $option.letters
        $isValue = $option.needsNextWord
    }
    $destination = [string]($plainWords | Select-Object -First 1)
    @{ letters = $letters; destination = $destination; hasCommand = $plainWords.Count -gt 1 }
}

function Expand-SshArgument($given) {
    if ($given -is [array] -and $script:hasTypedList) { return $given -join ',' }
    $given
}

function Join-SshArguments($given) {
    $joined = @()
    $start = ''
    foreach ($word in @($given | ForEach-Object { Expand-SshArgument $_ })) {
        $text = $start + [string]$word
        $isCutInTwo = -not $start -and $text -match '^-\S*:$'
        if ($isCutInTwo) { $start = $text; continue }
        $start = ''
        $joined += $text
    }
    if ($start) { $joined += $start }
    , [string[]]$joined
}

function Get-ShownServerName([string]$destination) {
    $name = $destination -replace '^ssh://', '' -replace '^.*@', ''
    if ($destination -notlike 'ssh://*') { return $name }
    $name = $name -replace '/.*$', ''
    if ($name -match '^\[(.*?)\]') { return $Matches[1] }
    $name -replace ':.*$', ''
}

function Get-SshProgram {
    Get-Command -Name ssh -CommandType Application -ErrorAction Ignore | Select-Object -First 1
}

function Get-SshReport([string[]]$words) {
    & (Get-SshProgram) -G @words 2>$null
}

function Read-SshSettings($report) {
    $settings = @{}
    foreach ($line in @($report)) {
        $name, $value = ([string]$line).Trim() -split ' ', 2
        if ($name) { $settings[$name] = $value }
    }
    $settings
}

function Test-OpensLogin($settings) {
    if (-not $settings['hostname']) { return $false }
    $command = $settings['remotecommand']
    if ($command -and $command -ne 'none') { return $false }
    if (@('no', 'false') -contains $settings['requesttty']) { return $false }
    if (@('none', 'subsystem') -contains $settings['sessiontype']) { return $false }
    if (@('yes', 'true') -contains $settings['stdinnull']) { return $false }
    @('yes', 'true') -notcontains $settings['forkafterauthentication']
}

function Find-SshLogin([string[]]$words) {
    $arguments = Read-SshArguments $words
    if (-not $arguments.destination -or $arguments.hasCommand) { return }
    if ($arguments.letters -cmatch "[$script:sshOptionsWithoutLogin]") { return }
    $settings = Read-SshSettings (Get-SshReport $words)
    if (-not (Test-OpensLogin $settings)) { return }
    @{
        name = Get-ShownServerName $arguments.destination
        hostName = $settings['hostname']
        port = $settings['port']
        user = $settings['user']
        letters = $arguments.letters
        destination = "$($settings['user'])@$($settings['hostname']):$($settings['port'])"
    }
}

function New-SshNumber {
    $bytes = New-Object byte[] $script:sshNumberLength
    $source = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    $source.GetBytes($bytes)
    $source.Dispose()
    -join ($bytes | ForEach-Object { $_.ToString('x2') })
}

function Get-SshCommand([string]$number) {
    $start = [System.IO.File]::ReadAllText((Join-Path $script:folder 'ssh-start')).Trim()
    $start.Replace('ESCAPE', $script:escape).Replace('BELL', $script:bell).Replace('NUMBER', $number)
}

function Send-SshStart($login) {
    $values = @($login.name, $login.hostName, $login.port, $login.user, $login.letters)
    $encoded = $values | ForEach-Object { [uri]::EscapeDataString([string]$_) }
    Send-Message (@('connecting', $login.number) + $encoded -join ';')
}

function Start-SshLogin([string[]]$words) {
    if ([Console]::IsInputRedirected -or [Console]::IsOutputRedirected) { return }
    if (Test-Path -LiteralPath (Join-Path $script:folder 'plain-ssh')) { return }
    $login = Find-SshLogin $words
    if (-not $login -or $script:plainDestinations -contains $login.destination) { return }
    $login.number = New-SshNumber
    $login.command = Get-SshCommand $login.number
    Send-SshStart $login
    $login
}

function Test-ConnectsAgain($login, [int]$status) {
    Send-Message "disconnected;$($login.number);$status"
    if ($status -eq 0) { return $false }
    $answer = ConvertFrom-Json $script:requests.ReadLine()
    if ($answer.line) {
        if ([Console]::CursorLeft -gt 0) { [Console]::WriteLine() }
        $Host.UI.Write("$($answer.line)`r`n")
    }
    if ($answer.connects_again) { $script:plainDestinations += $login.destination }
    $answer.connects_again
}

$script:sshFunction = {
    $program = Get-SshProgram
    $words = Join-SshArguments $args
    $login = Start-SshLogin $words
    if (-not $login) { & $program @words; return }
    & $program -t @words $login.command
    if (-not (Test-ConnectsAgain $login $global:LASTEXITCODE)) { return }
    & $program @words
}

function Get-CalledName($call) {
    $name = $call.GetCommandName()
    if (-not $name) { return '' }
    $alias = $ExecutionContext.InvokeCommand.GetCommand($name, 'Alias')
    if ($alias) { return $alias.Definition }
    $name
}

function Test-IsCaptured($call) {
    if ($call.Redirections.Count -gt 0) { return $true }
    for ($parent = $call.Parent; $parent; $parent = $parent.Parent) {
        if ($script:capturingParents -contains $parent.GetType().Name) { return $true }
        if (@($parent.PipelineElements).Count -gt 1) { return $true }
    }
    $false
}

function Test-CanBeLogin($call) {
    if (Test-IsCaptured $call) { return $false }
    $words = @($call.CommandElements | Select-Object -Skip 1 | ForEach-Object { $_.Extent.Text })
    $arguments = Read-SshArguments $words
    $arguments.destination -and -not $arguments.hasCommand
}

function Find-SshCalls($tree) {
    $calls = $tree.FindAll({ param($part) $part -is [System.Management.Automation.Language.CommandAst] }, $true)
    @($calls | Where-Object { (Get-CalledName $_) -eq 'ssh' })
}

function Test-HasTypedList($call) {
    @($call.CommandElements | Where-Object { $_ -is [System.Management.Automation.Language.ArrayLiteralAst] }).Count -gt 0
}

function Test-IsLastCall($tree, $call) {
    $lastStatement = $tree.EndBlock.Statements | Select-Object -Last 1
    [object]::ReferenceEquals($lastStatement, $call.Parent)
}

function Remove-SshFunction {
    $current = Get-Item -Path Function:ssh -ErrorAction Ignore
    if (-not $current) { return $true }
    if ($current.ScriptBlock.ToString() -ne $script:sshFunction.ToString()) { return $false }
    Remove-Item -Path Function:ssh
    $true
}

function Update-SshFunction([string]$text) {
    $script:endsWithSsh = $false
    if (-not (Remove-SshFunction)) { return }
    $tree = [System.Management.Automation.Language.Parser]::ParseInput($text, [ref]$null, [ref]$null)
    $calls = @(Find-SshCalls $tree)
    $untouchedCalls = @($calls | Where-Object { -not (Test-CanBeLogin $_) })
    if ($calls.Count -eq 0 -or $untouchedCalls.Count -gt 0) { return }
    if (-not (Get-SshProgram)) { return }
    Set-Item -Path Function:global:ssh -Value $script:sshFunction
    $script:endsWithSsh = Test-IsLastCall $tree $calls[-1]
    $script:hasTypedList = @($calls | Where-Object { Test-HasTypedList $_ }).Count -gt 0
}
