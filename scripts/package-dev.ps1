param([string]$OutputDirectory)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$projectRoot=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$version=(Get-Content -LiteralPath (Join-Path $projectRoot 'package.json') -Raw|ConvertFrom-Json).version
if(!$OutputDirectory){$OutputDirectory=Join-Path $projectRoot 'release'}
$OutputDirectory=[IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Force -Path $OutputDirectory|Out-Null
$prefix="PrismML-Tray-$version-dev-full"
$destination=Join-Path $OutputDirectory "PrismML-Tray_${version}_dev-full.zip"
$temporary=$destination+'.partial'
$rootFiles=@('.gitignore','README.md','THIRD_PARTY_NOTICES.md','开发包说明.txt','package.json','package-lock.json','tsconfig.json','vite.config.ts','index.html','config.example.json','src-tauri/Cargo.toml','src-tauri/Cargo.lock','src-tauri/build.rs','src-tauri/tauri.conf.json')
$sourceFolders=@('src','src-tauri/src','src-tauri/capabilities','src-tauri/icons','scripts','tests','docs','licenses')
$selected=[Collections.Generic.List[IO.FileInfo]]::new()
foreach($relative in $rootFiles){$selected.Add((Get-Item -LiteralPath (Join-Path $projectRoot $relative) -Force))}
foreach($relative in $sourceFolders){foreach($file in Get-ChildItem -LiteralPath (Join-Path $projectRoot $relative) -File -Recurse -Force){$selected.Add($file)}}
$engineFiles=@(Get-ChildItem -LiteralPath (Join-Path $projectRoot 'src-tauri/engine') -File|Where-Object {$_.Extension -eq '.dll' -or $_.Name -eq 'llama-server.exe'})
if(!($engineFiles|Where-Object Name -eq 'llama-server.exe')){throw '缺少 src-tauri/engine/llama-server.exe'}
foreach($file in $engineFiles){$selected.Add($file)}
$selected=@($selected|Sort-Object FullName -Unique)
$records=@();$lookup=@{}
foreach($file in $selected){
 if(!$file.FullName.StartsWith($projectRoot+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw '文件超出项目目录'}
 $relative=$file.FullName.Substring($projectRoot.Length+1).Replace('\','/')
 if($relative -match '(^|/)(node_modules|target|release|\.git)(/|$)' -or $relative -match '\.(gguf|log|zip)$'){throw "不应打包的文件：$relative"}
 $record=[ordered]@{path=$relative;bytes=$file.Length;sha256=(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
 $records+=$record;$lookup[$relative]=$record
}
$manifest=[ordered]@{format=1;project='PrismML Tray';version=$version;package='source-plus-binary-runtime';created_utc=[DateTime]::UtcNow.ToString('o');engine_files=$engineFiles.Count;models_included=$false;dependency_caches_included=$false;files=$records}
Write-Output "打包 $($selected.Count) 个文件，其中运行库 $($engineFiles.Count) 个…"
$archive=[IO.Compression.ZipFile]::Open($temporary,[IO.Compression.ZipArchiveMode]::Create)
try{
 foreach($file in $selected){$relative=$file.FullName.Substring($projectRoot.Length+1).Replace('\','/');[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$file.FullName,"$prefix/$relative",[IO.Compression.CompressionLevel]::Optimal)|Out-Null}
 $entry=$archive.CreateEntry("$prefix/PACKAGE-MANIFEST.json")
 $writer=[IO.StreamWriter]::new($entry.Open(),[Text.UTF8Encoding]::new($false))
 try{$writer.Write(($manifest|ConvertTo-Json -Depth 8))}finally{$writer.Dispose()}
}finally{$archive.Dispose()}
Write-Output '从 ZIP 逐项读取，验证大小与 SHA256…'
$archive=[IO.Compression.ZipFile]::OpenRead($temporary)
try{
 if($archive.Entries.Count -ne $selected.Count+1){throw 'ZIP 条目数异常'}
 foreach($entry in $archive.Entries){
  if($entry.FullName -eq "$prefix/PACKAGE-MANIFEST.json"){continue}
  if(!$entry.FullName.StartsWith("$prefix/",[StringComparison]::Ordinal)){throw 'ZIP 路径异常'}
  $relative=$entry.FullName.Substring($prefix.Length+1);$expected=$lookup[$relative]
  if(!$expected -or $entry.Length -ne $expected.bytes){throw "ZIP 大小校验失败：$relative"}
  $stream=$entry.Open();$sha=[Security.Cryptography.SHA256]::Create()
  try{$actual=[BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant()}finally{$sha.Dispose();$stream.Dispose()}
  if($actual -ne $expected.sha256){throw "ZIP 哈希校验失败：$relative"}
 }
}finally{$archive.Dispose()}
Move-Item -LiteralPath $temporary -Destination $destination -Force
$hash=(Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $([IO.Path]::GetFileName($destination))"|Set-Content -LiteralPath ($destination+'.sha256') -Encoding ascii
[ordered]@{path=$destination;bytes=(Get-Item -LiteralPath $destination).Length;files=$selected.Count;engine_files=$engineFiles.Count;sha256=$hash;verified=$true}|ConvertTo-Json|Write-Output
