param([Parameter(Mandatory)][string]$Wasm2Js)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$tmp=Join-Path $root 'target/camera-script'
[void](New-Item $tmp -ItemType Directory -Force)
& rustc --edition=2021 --target wasm32-unknown-unknown --crate-type cdylib -C opt-level=z -C panic=abort -C 'link-arg=-zstack-size=4096' "$root/src/camera_sway.rs" -o "$tmp/sway.wasm"
if($LASTEXITCODE){throw 'Rust camera build failed'}
& $Wasm2Js "$tmp/sway.wasm" -Oz -o "$tmp/sway.js"
if($LASTEXITCODE){throw 'Camera script translation failed'}
$s=[IO.File]::ReadAllText("$tmp/sway.js")
$a=$s.IndexOf('function asmFunc(');$b=$s.IndexOf('var retasmFunc')
if($a -lt 0 -or $b -le $a){throw 'Unexpected Binaryen output'}
$s=$s.Substring(0,$b)+"`nconst filter = asmFunc({}).sway;"
if($s -match '(?m)^(export|import) '){throw 'Unexpected external camera dependency'}
$adapter=[IO.File]::ReadAllText("$PSScriptRoot/camera_bridge.js").Replace('/* @RUST_FILTER@ */',$s)
[IO.File]::WriteAllText("$root/dist/assets/editor/camera_sway.js",$adapter.Replace("`r`n","`n"),[Text.UTF8Encoding]::new($false))
& rustc --edition=2021 --target wasm32-unknown-unknown --crate-type cdylib -C opt-level=z -C panic=abort -C 'link-arg=-zstack-size=4096' "$root/src/shake.rs" -o "$tmp/shake.wasm"
if($LASTEXITCODE){throw 'Shake build failed'}
& $Wasm2Js "$tmp/shake.wasm" -Oz -o "$tmp/shake.js"
if($LASTEXITCODE){throw 'Shake translation failed'}
$s=[IO.File]::ReadAllText("$tmp/shake.js")
$b=$s.IndexOf('var retasmFunc')
if($b -lt 0){throw 'Unexpected shake translation'}
$adapter=[IO.File]::ReadAllText("$PSScriptRoot/shake_bridge.js").Replace('/* @RUST_SHAKE@ */',$s.Substring(0,$b))
[IO.File]::WriteAllText("$root/dist/assets/editor/camera_shake.js",$adapter.Replace("`r`n","`n"),[Text.UTF8Encoding]::new($false))
