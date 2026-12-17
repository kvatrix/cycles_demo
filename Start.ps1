param([ValidatePattern('^[A-Za-z0-9_.-]+$')][string]$Demo,[string]$Hlae,[switch]$Check)
$ErrorActionPreference='Stop'
if(!$Hlae){$Hlae=Join-Path ([Environment]::GetFolderPath('Desktop')) 'HLAE_A\HLAE.exe'}
[xml]$profile=[IO.File]::ReadAllText("$env:APPDATA\HLAE\hlaeconfig.xml")
$cs2=[string]$profile.SelectSingleNode('//CustomLoader').ProgramPath
$adapter=(Join-Path (Split-Path $Hlae) 'x64\AfxHookSource2.dll')
if(!(Test-Path $Hlae) -or !(Test-Path $cs2) -or !(Test-Path $adapter)){throw 'HLAE, its original x64 adapter, or CS2 not found'}
$dll=(Resolve-Path -LiteralPath "$PSScriptRoot\dist\cycles_demo.dll").Path.Replace('\','/')
$game=(Get-Item -LiteralPath $cs2).Directory.Parent.Parent.FullName
$assets=Join-Path $game 'csgo\assets'
if(!(Test-Path -LiteralPath (Join-Path $assets 'editor\world_blades.vpk') -PathType Leaf)){
    throw "Editor assets not found. Extract cycles-demo-assets.zip into $(Join-Path $game 'csgo'). Expected: $assets"
}
$options="-steam -insecure -allow_third_party_software -console -novid -window -w 1280 -h 720"
if($Demo){$name=[IO.Path]::GetFileNameWithoutExtension($Demo);$options+=" +playdemo `"$name`""}
if($Check){[PSCustomObject]@{CS2=$cs2;HLAE=$Hlae;Adapter=$adapter;Assets=$assets;Options=$options};return}
if(Get-Process cs2 -ea SilentlyContinue){throw 'An existing CS2 session is open.'}
# Start-Process needs a single Windows command line. Preserve embedded console quotes.
$argsLine='-noConfig -customLoader -autoStart -noGui -programPath "'+$cs2+'" -hookDllPath "'+$adapter+'" -hookDllPath "'+$dll+'" -cmdLine "'+$options.Replace('"','\"')+'"'
$previousSearchPath=$env:USRLOCALCSGO
try {
    $env:USRLOCALCSGO=$assets
    Start-Process -FilePath $Hlae -ArgumentList $argsLine
} finally {$env:USRLOCALCSGO=$previousSearchPath}
