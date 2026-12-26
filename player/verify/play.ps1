param(
    [Parameter(Mandatory)][string]$Movie,
    [string]$Out = "work/player",
    [string]$Video = ""
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$third = $env:MM2_THIRD_PARTY ?? "$root\third_party"
$rom = $env:MM2_ROM ?? "$root\rom\mm2.nes"
$csc = $env:MM2_CSC ?? "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$dll = (Resolve-Path "$third\bizhawk\dll").Path
$exe = "$root\work\playharness.exe"
New-Item -ItemType Directory -Force "$root\work" | Out-Null
& $csc /nologo /platform:x64 /optimize+ "/out:$exe" "/r:$dll\BizHawk.Emulation.Common.dll" "/r:$dll\BizHawk.Emulation.Cores.dll" "/r:$dll\BizHawk.Common.dll" /r:System.Drawing.dll /r:System.Core.dll /r:System.IO.Compression.dll /r:netstandard.dll "$PSScriptRoot\PlayHarness.cs"
if ($LASTEXITCODE) { exit 1 }
$av = $Video ? @("--av-from", "13000") : @()
& $exe --third $third --rom $rom --movie $Movie --out $Out @av
if ($LASTEXITCODE) { exit 1 }
$ram = (Get-Content "$Out/ram.txt" -Raw).Trim() -split "\s+" | ForEach-Object { [Convert]::ToByte($_, 16) }
if (Test-Path "$Movie.ram") {
    $want = [IO.File]::ReadAllBytes((Resolve-Path "$Movie.ram").Path)
    $bad = @(0..2047 | Where-Object { $ram[$_] -ne $want[$_] }).Count
    "RAM bytes different: $bad"
}
if ($Video) {
    $ffmpeg = $env:FFMPEG ?? "ffmpeg"
    & $ffmpeg -v error -y -f rawvideo -pix_fmt bgra -s 256x224 -r 39375000/655171 -i "$Out/video.bgra" -f s16le -ar 44100 -ac 2 -i "$Out/audio.s16" -vf "scale=1168:896:flags=neighbor,format=yuv420p" -c:v libx264 -crf 18 -c:a aac -b:a 192k -movflags +faststart $Video
}
