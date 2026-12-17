param([string]$Source="$PSScriptRoot\dist\assets",[string]$Output="$PSScriptRoot\dist\cycles-demo-assets.zip")
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root=(Resolve-Path -LiteralPath $Source).Path.TrimEnd('\','/')
$Output=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
if(Test-Path -LiteralPath $Output){throw "Archive already exists: $Output"}
foreach($name in 'editor/world_blades.vpk','editor/agents.png','editor/gloves.png','editor/skins.png','editor/camera_shake.js','editor/camera_sway.js','editor/deaths/thumbs.png'){
    if(!(Test-Path -LiteralPath (Join-Path $root $name) -PathType Leaf)){throw "Missing asset: $name"}
}
$zip=[IO.Compression.ZipFile]::Open($Output,[IO.Compression.ZipArchiveMode]::Create)
$complete=$false
try {
    foreach($folder in 'editor','materials','models','particles','cycles/cod_grenades'){
        foreach($file in Get-ChildItem -LiteralPath (Join-Path $root $folder) -Recurse -File){
            $name=$file.FullName.Substring($root.Length+1).Replace('\','/')
            if($name -match '^materials/cycles_demo/paint/'){continue}
            $editorAsset=$name -match '^editor/(world_blades\.vpk|agents\.png|gloves\.png|skins\.png|camera_(shake|sway)\.js|deaths/[^/]+\.(jpg|png)|world_groups/.+\.vmdl_c)$'
            $gameAsset=$name -match '^(materials|models|particles)/.+\.(vmdl_c|vmat_c|vtex_c|vpcf_c)$'
            $codClip=$name -match '^cycles/cod_grenades/.+\.vnmclip_c$'
            if(!($editorAsset -or $gameAsset -or $codClip)){continue}
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$file.FullName,"assets/$name") | Out-Null
        }
    }
    foreach($file in (Get-ChildItem -LiteralPath "$PSScriptRoot\licenses" -Filter '*.txt' -File)){
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$file.FullName,"assets/editor/licenses/$($file.Name)") | Out-Null
    }
    $complete=$true
} finally {
    $zip.Dispose()
    if(!$complete){Remove-Item -LiteralPath $Output}
}
Get-Item -LiteralPath $Output
