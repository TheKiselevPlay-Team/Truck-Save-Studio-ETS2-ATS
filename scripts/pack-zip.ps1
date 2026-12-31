#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][string]$Directory
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$program = Get-Item -LiteralPath $Source
$name = 'truck-save-studio.exe'
if ($program.Name -cne $name -or $program.VersionInfo.ProductName -ne 'Truck Save Studio') {
    throw 'Unexpected program'
}
$folder = (Get-Item -LiteralPath $Directory).FullName
$destination = Join-Path $folder 'truck-save-studio.zip'
$stage = Join-Path $folder ('.stage-' + [guid]::NewGuid())

$root = Split-Path -Parent $PSScriptRoot
$files = [ordered]@{ 'truck-save-studio.exe' = $program.FullName }
foreach ($relative in @(
    'README.md', 'LICENSE', 'CHANGELOG.md', 'docs/cover.svg',
    'docs/README.en.md', 'docs/guide.ru.md', 'docs/releases.ru.md',
    'scripts/register_explorer.ps1', 'assets/geography/NOTICE.md'
)) {
    $files[$relative] = Join-Path $root $relative
}
$files['SHA256SUMS.txt'] = Join-Path $program.Directory.FullName 'SHA256SUMS.txt'

function Confirm-StudioZip([string]$Path) {
    $archive = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        if ($archive.Entries.Count -ne $files.Count) {
            throw "Unexpected ZIP contents in $Path"
        }
        foreach ($key in $files.Keys) {
            $entry = $archive.GetEntry($key)
            if (!$entry) { throw "Missing ZIP entry $key" }
            $stream = $entry.Open()
            try { $actual = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
            finally { $stream.Dispose() }
            if ($actual -ne (Get-FileHash -LiteralPath $files[$key] -Algorithm SHA256).Hash) {
                throw "ZIP verification failed for $key"
            }
        }
    } finally { $archive.Dispose() }
}

try {
    $archive = [IO.Compression.ZipFile]::Open($stage, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($key in $files.Keys) {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $files[$key], $key)
        }
    } finally { $archive.Dispose() }
    Confirm-StudioZip $stage
    if ([IO.File]::Exists($destination)) {
        [IO.File]::Replace($stage, $destination, [System.Management.Automation.Language.NullString]::Value)
    } else {
        [IO.File]::Move($stage, $destination)
    }
    Get-FileHash -LiteralPath $destination -Algorithm SHA256
} finally {
    if ([IO.File]::Exists($stage)) { Remove-Item -LiteralPath $stage }
}
