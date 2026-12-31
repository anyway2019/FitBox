# Resolve tags only after building, in the serialized publish job. The checkout
# must include all tags so annotated tags can be compared with the pushed commit.
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string] $Version,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string] $Commit
)

$ErrorActionPreference = 'Stop'

function Get-FitBoxTagCommit([string] $Tag) {
    $existing = git tag --list $Tag
    if ($LASTEXITCODE) { throw "Cannot list tag $Tag" }
    if ($existing) {
        $sha = git rev-parse --verify "refs/tags/$Tag^{commit}"
        if ($LASTEXITCODE) { throw "Cannot resolve tag $Tag" }
        return $sha
    }
}

$tag = "v$Version"
$target = Get-FitBoxTagCommit $tag
$prerelease = 'false'
if ($target -and $target -ne $Commit) {
    # A second push with the same Cargo version must not replace stable binaries.
    $tag = "$tag-build.$($Commit.Substring(0, 12))"
    $prerelease = 'true'
    $target = Get-FitBoxTagCommit $tag
    if ($target -and $target -ne $Commit) { throw "Tag collision on $tag" }
}

$notes = "FitBox $tag" + [Environment]::NewLine + [Environment]::NewLine + "Built from commit $Commit."
if ($prerelease -eq 'false') {
    $changelog = Get-Content -LiteralPath CHANGELOG.md -Raw -Encoding UTF8
    $section = '(?ms)^## \[' + [regex]::Escape($Version) + '\][^\r\n]*\r?\n.*?(?=^## |\z)'
    $entry = [regex]::Match($changelog, $section)
    if ($entry.Success) { $notes = $entry.Value.Trim() }
}
Set-Content -LiteralPath release-notes.md -Value $notes -Encoding utf8NoBOM
"tag=$tag" >> $env:GITHUB_OUTPUT
"prerelease=$prerelease" >> $env:GITHUB_OUTPUT
Write-Host "Publishing $tag from $Commit (prerelease=$prerelease)"
