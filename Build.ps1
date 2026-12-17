param([string]$HlaeCheckout="$env:LOCALAPPDATA\Temp\opencode\cine-hlae-interface",[switch]$EditorOnly,[switch]$LegacyAdapter)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    cargo build --release --locked
    if($LASTEXITCODE){throw 'Rust build failed'}
    New-Item dist -ItemType Directory -Force | Out-Null
    if(!$LegacyAdapter){
        Copy-Item target/release/cycles_demo.dll dist/cycles_demo.dll -Force;return
    }
    $vs='F:\Program Files\Microsoft Visual Studio\2022\Community'
    if(!(Test-Path "$vs\Common7\Tools\VsDevCmd.bat")){$vs='C:\BuildTools\2022'}
    $python='C:\Program Files\Blender Foundation\Blender 5.0\5.0\python\bin\python.exe'
    if(!(Test-Path $python)){$python=(Get-Command python).Source}
    & cmd.exe /d /c "call `"$vs\Common7\Tools\VsDevCmd.bat`" -arch=x64 -no_logo && `"$python`" host\build.py `"$HlaeCheckout`""
    if($LASTEXITCODE){throw 'HLAE adapter build failed'}
    Copy-Item target/release/cycles_demo.dll dist/cycles_demo.dll -Force
} finally {Pop-Location}
