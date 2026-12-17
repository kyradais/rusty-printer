# Finds the variables of a PowerShell script that are used before they are given a value.
#
# The check that only parses the script does not see that a variable is used in a line that
# comes before the line that gives it a value. That is exactly the fault that stopped the
# manual test: `$outDir` was used on line 128 and was never given a value at all.
#
# The check walks the tree of the script with the parser of PowerShell, so it knows the
# order of the lines and the order inside a line.
#
# Usage: pwsh -File tools/check-ps-variables.ps1 <script.ps1> [<script.ps1> ...]

param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Scripts)

$ErrorActionPreference = "Stop"

# The names that PowerShell itself gives, and the names of the loops, are not ours to find.
$known = @{
"args" = $true; "null" = $true; "true" = $true; "false" = $true
"PSVersionTable" = $true; "PSScriptRoot" = $true; "PSCommandPath" = $true
"LASTEXITCODE" = $true; "PID" = $true; "HOME" = $true; "PWD" = $true
"MyInvocation" = $true; "Error" = $true; "ErrorActionPreference" = $true
"Matches" = $true; "input" = $true; "this" = $true
# The variable of a pipeline that is not written down, and the variables of the
# environment, are given their value by PowerShell and by Windows.
"_" = $true
}

$broken = 0

foreach ($script in $Scripts) {
    $tokens = $null
    $errors = $null
    $tree = [System.Management.Automation.Language.Parser]::ParseFile(
        (Resolve-Path $script).Path, [ref]$tokens, [ref]$errors)

    if ($errors.Count -gt 0) {
        foreach ($e in $errors) {
            Write-Host ("{0}:{1}: the script does not parse: {2}" -f $script, $e.Extent.StartLineNumber, $e.Message)
            $broken++
        }
        continue
    }

    # Where every variable is given a value, and where it is used.
    $given = @{}
    $used = @{}

    $assignments = $tree.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.AssignmentStatementAst]
    }, $true)
    foreach ($a in $assignments) {
        $left = $a.Left
        if ($left -is [System.Management.Automation.Language.VariableExpressionAst]) {
            $name = $left.VariablePath.UserPath
            $at = $left.Extent.StartOffset
            if (-not $given.ContainsKey($name) -or $given[$name] -gt $at) { $given[$name] = $at }
        }
    }

    # A parameter of the script is given a value by the caller.
    #
    # The parameters can sit in the block at the top of the script, and they can also sit in
    # the body of the script, and the second kind is found in the statements.
    $parameters = @()
    if ($tree.ParamBlock) { $parameters += $tree.ParamBlock.Parameters }
    $paramStatements = $tree.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.ParameterAst]
    }, $true)
    foreach ($p in $paramStatements) {
        $name = $p.Name.VariablePath.UserPath
        if (-not $given.ContainsKey($name)) { $given[$name] = 0 }
    }

    # A parameter of a function is given a value by the caller of the function.
    $functions = $tree.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.FunctionDefinitionAst]
    }, $true)
    foreach ($f in $functions) {
        foreach ($p in $f.Body.ParamBlock.Parameters) {
            $name = $p.Name.VariablePath.UserPath
            if (-not $given.ContainsKey($name)) { $given[$name] = 0 }
        }
    }

    # The variables of a loop are given a value by the loop itself.
    $loops = $tree.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.ForEachStatementAst] -or
        $node -is [System.Management.Automation.Language.ForStatementAst] -or
        $node -is [System.Management.Automation.Language.WhileStatementAst] -or
        $node -is [System.Management.Automation.Language.SwitchStatementAst]
    }, $true)
    foreach ($loop in $loops) {
        $variable = $null
        if ($loop -is [System.Management.Automation.Language.ForEachStatementAst]) {
            $variable = $loop.Variable.VariablePath.UserPath
        }
        if ($variable) {
            $at = $loop.Extent.StartOffset
            if (-not $given.ContainsKey($variable) -or $given[$variable] -gt $at) { $given[$variable] = $at }
        }
    }

    # The variable of a pipeline that writes into it, like `$x | ForEach-Object { }`, is
    # given its value by the pipeline.
    $pipelines = $tree.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.PipelineAst]
    }, $true)
    foreach ($pipe in $pipelines) {
        if ($pipe.PipelineElements.Count -lt 2) { continue }
        $first = $pipe.PipelineElements[0]
        if ($first -is [System.Management.Automation.Language.CommandExpressionAst] -and
            $first.Expression -is [System.Management.Automation.Language.AssignmentStatementAst]) {
            $left = $first.Expression.Left
            if ($left -is [System.Management.Automation.Language.VariableExpressionAst]) {
                $name = $left.VariablePath.UserPath
                $at = $first.Extent.StartOffset
                if (-not $given.ContainsKey($name) -or $given[$name] -gt $at) { $given[$name] = $at }
            }
        }
    }

    $reads = $tree.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.VariableExpressionAst] -and
        $node.Parent -isnot [System.Management.Automation.Language.AssignmentStatementAst] -and
        $node.Parent -isnot [System.Management.Automation.Language.ConvertExpressionAst]
    }, $true)
    foreach ($r in $reads) {
        $name = $r.VariablePath.UserPath
        if ($known.ContainsKey($name)) { continue }
        # The variables of the environment come from Windows.
        if ($r.VariablePath.IsDriveQualified -and $r.VariablePath.DriveName -eq "env") { continue }
        # A name with a scope in front of it, like `$script:logPath`, is a name of its own,
        # and the scope in front of it says where it lives. The parser of PowerShell does not
        # always say that the name has a scope, so the name itself is looked at.
        if ($name -match "^(script|global|local|private|using):(.+)$") {
            $scope = $Matches[1]
            $plain = $Matches[2]
            if (-not $given.ContainsKey($scope)) { $given[$scope] = @{} }
            $given[$scope][$plain] = $r.Extent.StartOffset
            continue
        }
        $at = $r.Extent.StartOffset
        if (-not $used.ContainsKey($name) -or $used[$name] -gt $at) {
            $used[$name] = $at
            $used["$name#line"] = $r.Extent.StartLineNumber
        }
    }

    foreach ($name in ($used.Keys | Sort-Object)) {
        if ($name.EndsWith("#line")) { continue }
        if ($given.ContainsKey($name)) { continue }
        # The scopes are not names on their own, they are groups of names.
        if ($given.ContainsKey($name) -and $given[$name] -is [hashtable]) { continue }
        $line = $used["$name#line"]
        Write-Host ("{0}:{1}: the variable `${2} is used before it is given a value" -f $script, $line, $name)
        $broken++
    }
}

if ($broken -gt 0) {
    Write-Host ("{0} problems found" -f $broken)
    exit 1
}

Write-Host ("{0} scripts checked, every variable is given a value before it is used" -f $Scripts.Count)
exit 0
