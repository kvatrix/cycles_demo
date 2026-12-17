param([switch]$Start,[switch]$Build,[switch]$Unload,[ValidatePattern('^[A-Za-z0-9_.-]+$')][string]$Demo)
$ErrorActionPreference='Stop'
$py='C:\Program Files\Blender Foundation\Blender 5.0\5.0\python\bin\python.exe'
if(!(Test-Path $py)){$py=(Get-Command python).Source}
$opts=@('-B',"$PSScriptRoot\verification\session.py")
if($Start){$opts+='--start'}
if($Build){$opts+='--build'}
if($Unload){$opts+='--unload'}
if($Demo){$opts+=@('--demo',$Demo)}
& $py @opts
exit $LASTEXITCODE
