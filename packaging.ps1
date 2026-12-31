#Requires -Version 5.1
[CmdletBinding()]
param([switch]$BuildOnly)
$ErrorActionPreference = 'Stop'
$oldCargoTarget=$env:CARGO_TARGET_DIR
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    $target='x86_64-pc-windows-msvc'
    $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target'
    function Invoke-StudioCargo {
        & cargo @args
        if($LASTEXITCODE -ne 0){ throw "cargo $args failed ($LASTEXITCODE)" }
    }
    Invoke-StudioCargo fmt --all '--' --check
    Invoke-StudioCargo check --locked --target $target
    Invoke-StudioCargo clippy --locked --all-targets --all-features --target $target '--' -D warnings
    Invoke-StudioCargo test --locked --target $target
    # Keep absolute developer paths out of panic locations embedded in the EXE.
    $flags = @()
    if ($oldFlags) { $flags += $oldFlags }
    elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS -split '\s+' }
    $flags += "-Ctarget-feature=+crt-static"
    $flags += "--remap-path-prefix=$env:USERPROFILE=/build"
    $flags += "--remap-path-prefix=$PSScriptRoot=/studio"
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    Invoke-StudioCargo build --locked --release --target $target
    $metadata=Invoke-StudioCargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $binary=@($metadata.packages[0].targets | Where-Object { $_.kind -contains 'bin' })
    if ($binary.Count -ne 1 -or $binary[0].name -ne 'truck-save-studio'){throw 'Unexpected Cargo binary'}
    $name=$binary[0].name+'.exe'
    $source=Join-Path $env:CARGO_TARGET_DIR "$target\release\$name"
    $destination=Join-Path $PSScriptRoot $name
    $temp=Join-Path $PSScriptRoot ('.stage-'+[guid]::NewGuid())
    if(!(Test-Path -LiteralPath $source -PathType Leaf)){throw "Missing $source"}
    if((Get-Item -LiteralPath $source).VersionInfo.FileVersion -ne $metadata.packages[0].version){throw 'Version mismatch'}
    $image=[Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($source))
    if($image -match '(?i)[a-z]:[\\/]Users[\\/]' -or $image.Contains($PSScriptRoot)){throw 'Build contains a local path'}
    if($BuildOnly){Get-FileHash -LiteralPath $source;return}
    try {
        [IO.File]::Copy($source,$temp,$false)
        if ((Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $temp).Hash){throw 'Staging failed'}
        if([IO.File]::Exists($destination)){
            if((Get-Item -LiteralPath $destination).VersionInfo.ProductName -ne 'Truck Save Studio'){throw 'Unexpected file at destination'}
            if ((Get-FileHash -LiteralPath $destination).Hash -eq (Get-FileHash -LiteralPath $temp).Hash) {
                Get-FileHash -LiteralPath $destination
                return
            }
            [IO.File]::Replace($temp,$destination,($temp+".old"))
            if ((Get-FileHash -LiteralPath $destination).Hash -ne (Get-FileHash -LiteralPath $source).Hash) { throw 'Installed file mismatch' }
            try { Remove-Item -LiteralPath ($temp+".old") }
            catch [System.UnauthorizedAccessException], [System.IO.IOException] {
                Write-Warning "Build installed. Close the previous instance before removing its locked file: $temp.old"
            }
        }else{[IO.File]::Move($temp,$destination)}
        Get-FileHash -LiteralPath $destination
    }finally{
        if(Test-Path -LiteralPath $temp){Remove-Item -LiteralPath $temp}
    }
}finally{$env:CARGO_TARGET_DIR=$oldCargoTarget;$env:CARGO_ENCODED_RUSTFLAGS=$oldFlags;Pop-Location}
