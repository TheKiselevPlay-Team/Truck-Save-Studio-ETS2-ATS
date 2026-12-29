#Requires -Version 5.1
$ErrorActionPreference='Stop'
try {
    foreach($name in 'rustup','rustc','cargo','git'){
        if(!(Get-Command $name -ErrorAction SilentlyContinue)){throw "Install $name and refresh PATH"}
        & $name --version
        if($LASTEXITCODE){ throw "Check $name PATH" }
    }
    $target='x86_64-pc-windows-msvc'
    if((rustup target list --installed) -notcontains $target){throw "rustup target add $target"}
    if((rustup show active-toolchain) -notmatch "stable-$target"){throw "rustup default stable-$target"}
    foreach($part in 'rustfmt','clippy'){
        if((rustup component list --installed) -notcontains "$part-$target"){throw "rustup component add $part"}
    }
    $vs="${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $path=& $vs -products * -version '[17,18)' -requires Microsoft.VisualStudio.Workload.VCTools Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -latest -find 'VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe' | Select-Object -First 1
    if(!$path -or !(Test-Path (Join-Path (Split-Path $path) 'cl.exe'))){throw 'Install VS 2022 Build Tools, Desktop development with C++ and MSVC x64/x86'}
    Write-Output $path
    $kits=(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots').KitsRoot10
    $sdk=Get-ChildItem (Join-Path $kits 'Lib') -Directory | Where-Object {
        (Test-Path "$($_.FullName)\um\x64\kernel32.lib") -and (Test-Path "$($_.FullName)\ucrt\x64\ucrt.lib") -and (Test-Path "$kits\Include\$($_.Name)\um\Windows.h") -and (Test-Path "$kits\bin\$($_.Name)\x64\rc.exe")
    }
    if(!$sdk){throw 'Install Windows 10/11 SDK in Visual Studio Installer'}
    Write-Output $sdk.FullName
    exit 0
} catch { Write-Error $_ -ErrorAction Continue; exit 1 }
