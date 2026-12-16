param([Parameter(Mandatory = $true)][string]$Directory)
$ErrorActionPreference = 'Stop'

# CI-only native tools. Pinned releases and verified SHA-256, no installer or PATH changes.
$toolRoot = [IO.Path]::GetFullPath($Directory)
New-Item -ItemType Directory -Path $toolRoot -Force | Out-Null

function Get-VerifiedArtifact([string]$Url, [string]$Name, [string]$Sha256) {
    $target = Join-Path $toolRoot $Name
    if (-not (Test-Path -LiteralPath $target) -or (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $Sha256) {
        & curl.exe --fail --location --silent --show-error --max-time 180 --retry 2 --retry-max-time 300 --output $target $Url
        if ($LASTEXITCODE -ne 0) { throw "Could not fetch pinned artifact: $Name" }
    }
    if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $Sha256) { throw "Invalid checksum: $Name" }
    return $target
}

$ytDlp = Get-VerifiedArtifact 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.08.19/yt-dlp.exe' 'yt-dlp.exe' '66674953fe251b89f4d08c5f0e35e0728679bd67ab3d7d05c0562af101dd3e7a'
$ffmpegZip = Get-VerifiedArtifact 'https://github.com/GyanD/codexffmpeg/releases/download/8.1.2/ffmpeg-8.1.2-essentials_build.zip' 'ffmpeg-8.1.2.zip' 'db580001caa24ac104c8cb856cd113a87b0a443f7bdf47d8c12b1d740584a2ec'
$ffmpegRoot = Join-Path $toolRoot 'ffmpeg-8.1.2-essentials_build'
if (-not (Test-Path -LiteralPath (Join-Path $ffmpegRoot 'bin/ffmpeg.exe'))) {
    Expand-Archive -LiteralPath $ffmpegZip -DestinationPath $toolRoot
}
$env:MEDIA_DOWNLOADER_YT_DLP_PATH = $ytDlp
$env:MEDIA_DOWNLOADER_FFMPEG_PATH = Join-Path $ffmpegRoot 'bin/ffmpeg.exe'
$env:MEDIA_DOWNLOADER_FFPROBE_PATH = Join-Path $ffmpegRoot 'bin/ffprobe.exe'
if ($env:GITHUB_ENV) {
    @("MEDIA_DOWNLOADER_YT_DLP_PATH=$env:MEDIA_DOWNLOADER_YT_DLP_PATH", "MEDIA_DOWNLOADER_FFMPEG_PATH=$env:MEDIA_DOWNLOADER_FFMPEG_PATH", "MEDIA_DOWNLOADER_FFPROBE_PATH=$env:MEDIA_DOWNLOADER_FFPROBE_PATH") | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
}
