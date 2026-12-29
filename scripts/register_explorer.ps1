#Requires -Version 5.1
[CmdletBinding()]
param([ValidateSet('ru','en')][string]$Language='ru',[switch]$Remove)
$ErrorActionPreference = 'Stop'
$program=Join-Path (Split-Path $PSScriptRoot -Parent) 'truck-save-studio.exe'
$cmd='"'+$program+'" --open-sii "%1"'
$progID='TruckSaveStudio.SII'
$verb='SystemFileAssociations\.sii\shell\TruckSaveStudio.Decrypt'
$app='Applications\truck-save-studio.exe'
$classes=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Classes',$true)
if(!$classes){throw 'HKCU\Software\Classes unavailable'}
function Set-StudioString([string]$Key,[string]$Name,[string]$Value){
    $k=$classes.CreateSubKey($Key)
    try{$k.SetValue($Name,$Value,[Microsoft.Win32.RegistryValueKind]::String)}finally{$k.Dispose()}
}
try{
    $commands=@{$progID='shell\open\command';$app='shell\open\command';$verb='command'}
    foreach($path in $commands.Keys){
        $k=$classes.OpenSubKey($path)
        if($k){
            try{
                $operation=$k.OpenSubKey($commands[$path])
                if(!$operation){throw "Key already in use: $path"}
                try{if($operation.GetValue('') -ne $cmd){throw "Another application owns $path"}}finally{$operation.Dispose()}
            }finally{$k.Dispose()}
        }
    }
    if($Remove){
        $k=$classes.OpenSubKey('.sii\OpenWithProgids',$true)
        if($k){try{$k.DeleteValue($progID,$false)}finally{$k.Dispose()}}
        foreach($p in $commands.Keys){$classes.DeleteSubKeyTree($p,$false)}
    }else{
        if((Get-Item -LiteralPath $program).VersionInfo.ProductName -ne 'Truck Save Studio'){throw 'Build Truck Save Studio first'}
        $caption=if($Language -eq 'ru'){'Расшифровать в Truck Save Studio'}else{'Decrypt in Truck Save Studio'}
        foreach($p in $commands.Keys){Set-StudioString "$p\$($commands[$p])" '' $cmd}
        Set-StudioString $verb 'MUIVerb' $caption
        Set-StudioString $verb 'Icon' ('"'+$program+'",0')
        Set-StudioString $verb 'MultiSelectModel' 'Single'
        Set-StudioString $progID '' 'Truck Save Studio SII'
        Set-StudioString "$progID\DefaultIcon" '' ('"'+$program+'",0')
        Set-StudioString $app 'FriendlyAppName' 'Truck Save Studio'
        Set-StudioString "$app\SupportedTypes" '.sii' ''
        Set-StudioString '.sii\OpenWithProgids' $progID ''
    }
}finally{$classes.Dispose()}
if(!('StudioAssociationChange' -as [type])){
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class StudioAssociationChange {
    [DllImport("shell32.dll")]
    public static extern void SHChangeNotify(int eventId, uint flags, IntPtr item1, IntPtr item2);
}
'@
}
[StudioAssociationChange]::SHChangeNotify(0x08000000,0,[IntPtr]::Zero,[IntPtr]::Zero)
