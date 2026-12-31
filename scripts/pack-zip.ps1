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

function Get-StudioZipEntryHash([string]$Path) {
    $archive = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        if ($archive.Entries.Count -ne 1 -or $archive.Entries[0].FullName -cne $name) {
            throw "Unexpected ZIP contents in $Path"
        }
        $stream = $archive.Entries[0].Open()
        try { (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
        finally { $stream.Dispose() }
    } finally { $archive.Dispose() }
}

$hash = (Get-FileHash -LiteralPath $program.FullName -Algorithm SHA256).Hash
try {
    $archive = [IO.Compression.ZipFile]::Open($stage, [IO.Compression.ZipArchiveMode]::Create)
    try {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $program.FullName, $name)
    } finally { $archive.Dispose() }
    if ((Get-StudioZipEntryHash $stage) -ne $hash) { throw 'ZIP verification failed' }
    if ([IO.File]::Exists($destination)) {
        if ((Get-StudioZipEntryHash $destination) -ne $hash) {
            [IO.File]::Replace($stage, $destination, [System.Management.Automation.Language.NullString]::Value)
        }
    } else {
        [IO.File]::Move($stage, $destination)
    }
    Get-FileHash -LiteralPath $destination -Algorithm SHA256
} finally {
    if ([IO.File]::Exists($stage)) { Remove-Item -LiteralPath $stage }
}
