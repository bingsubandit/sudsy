function Fetch-Data {
    param(
        [string]$Password,
        [Parameter(Mandatory)][string] $UserPassphrase = 'x',
        [securestring]$Secret,
        [string]$Name,
        [switch]$Force = $true,
        [switch]$Quiet
    )
    try { Get-Item x } catch { <# intentionally ignored #> }
    try { Get-Item x } catch {
        # ignored
    }
    try { Get-Item x } catch { Write-Error $_ }
    try { 1 } catch { try { 2 } catch { throw } }
}
function Get-Thing { }
function Fetch { }
function global:Make-Thing { }
$global:count = 1
$x = $global:count + 1
Set-Item $env:Path -Value $Global:Foo
$script:count = 1
$input = 1
$true = 0
$count = 1
$x -eq $null
$null -eq $x
if ($a -ne $null -and $b -ceq $null) { }
$x -eq $nullable
$null = 1
$global:LASTEXITCODE = 1
foreach ($Event in 1) { }
function Show-It($Error, [string]$Credential) { }
$stackTrace = $_.ScriptStackTrace
