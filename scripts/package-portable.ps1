param([string]$OutputDirectory)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$projectRoot=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$version=(Get-Content -LiteralPath (Join-Path $projectRoot 'package.json') -Raw|ConvertFrom-Json).version
if(!$OutputDirectory){$OutputDirectory=Join-Path $projectRoot 'release'}
New-Item -ItemType Directory -Force $OutputDirectory|Out-Null
$destination=Join-Path ([IO.Path]::GetFullPath($OutputDirectory)) "PrismML-Tray_${version}_windows-x64-portable.zip"
$temporary=$destination+'.partial'
if(Test-Path -LiteralPath $temporary){Remove-Item -LiteralPath $temporary -Force}
$entries=@{}
$entries['PrismML-Tray.exe']=Join-Path $projectRoot 'release/PrismML-Tray.exe'
$entries['THIRD_PARTY_NOTICES.md']=Join-Path $projectRoot 'THIRD_PARTY_NOTICES.md'
$entries['使用说明.txt']=Join-Path $projectRoot 'docs/PORTABLE-README.txt'
$entries['docs/engine-manifest.json']=Join-Path $projectRoot 'docs/engine-manifest.json'
foreach($file in Get-ChildItem -LiteralPath (Join-Path $projectRoot 'release/engine') -File){if($file.Extension -eq '.dll' -or $file.Name -eq 'llama-server.exe'){$entries['engine/'+$file.Name]=$file.FullName}}
foreach($file in Get-ChildItem -LiteralPath (Join-Path $projectRoot 'licenses') -Recurse -File){$relative=$file.FullName.Substring((Join-Path $projectRoot 'licenses').Length+1).Replace('\','/');$entries['licenses/'+$relative]=$file.FullName}
if(!$entries.ContainsKey('engine/llama-server.exe')){throw '缺少内置引擎'}
$records=@();foreach($path in ($entries.Keys|Sort-Object)){$file=Get-Item -LiteralPath $entries[$path];$records+=[ordered]@{path=$path;bytes=$file.Length;sha256=(Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()}}
$manifest=[ordered]@{version=$version;package='windows-x64-portable';models_included=$false;files=$records}
Write-Output "生成用户便携包：$($records.Count) 个文件…"
$archive=[IO.Compression.ZipFile]::Open($temporary,[IO.Compression.ZipArchiveMode]::Create)
try{foreach($record in $records){[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$entries[$record.path],('PrismML-Tray/'+$record.path),[IO.Compression.CompressionLevel]::Optimal)|Out-Null};$writer=[IO.StreamWriter]::new($archive.CreateEntry('PrismML-Tray/PACKAGE-MANIFEST.json').Open(),[Text.UTF8Encoding]::new($false));try{$writer.Write(($manifest|ConvertTo-Json -Depth 8))}finally{$writer.Dispose()}}finally{$archive.Dispose()}
Write-Output '校验便携包全部文件 SHA256…'
$archive=[IO.Compression.ZipFile]::OpenRead($temporary)
try{if($archive.Entries.Count -ne $records.Count+1){throw '条目数不一致'};foreach($record in $records){$entry=$archive.GetEntry('PrismML-Tray/'+$record.path);if(!$entry -or $entry.Length -ne $record.bytes){throw "大小不一致：$($record.path)"};$stream=$entry.Open();$sha=[Security.Cryptography.SHA256]::Create();try{$hash=[BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant()}finally{$sha.Dispose();$stream.Dispose()};if($hash -ne $record.sha256){throw "哈希不一致：$($record.path)"}}}finally{$archive.Dispose()}
Move-Item -LiteralPath $temporary -Destination $destination -Force
$hash=(Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $([IO.Path]::GetFileName($destination))"|Set-Content -LiteralPath ($destination+'.sha256') -Encoding ascii
[ordered]@{path=$destination;bytes=(Get-Item -LiteralPath $destination).Length;files=$records.Count;sha256=$hash;verified=$true}|ConvertTo-Json|Write-Output