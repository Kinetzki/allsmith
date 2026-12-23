# Downloads the sources that belong to every release into .deps/sources and verifies their checksums. The licenses of
# OCCT, FFmpeg and FreeImage want them offered together with the installer, which contains the libraries.
$ErrorActionPreference = 'Stop'

$archives = @(
    @{ Name = 'OCCT-8.0.2.tar.gz'; Url = 'https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/V8_0_2.tar.gz'; Sha256 = '4b3ecaa559cd4f772a8a763668ca692bf79a36b05c41e8871139eb8d4625de9c' }
    @{ Name = 'ffmpeg-3.3.4.tar.xz'; Url = 'https://ffmpeg.org/releases/ffmpeg-3.3.4.tar.xz'; Sha256 = '98b97e1b908dfeb6aeb6d407e5a5eacdfc253a40c2d195f5867ed2d1d46ea957' }
    @{ Name = 'FreeImage-3.18.0.zip'; Url = 'https://downloads.sourceforge.net/project/freeimage/Source%20Distribution/3.18.0/FreeImage3180.zip'; Sha256 = 'f41379682f9ada94ea7b34fe86bf9ee00935a3147be41b6569c9605a53e438fd' }
)

$curl = "$env:SystemRoot\System32\curl.exe"
$sources = Join-Path (Split-Path $PSScriptRoot -Parent) '.deps\sources'
New-Item -ItemType Directory -Force $sources | Out-Null

foreach ($archive in $archives) {
    $file = Join-Path $sources $archive.Name
    if (-not (Test-Path $file)) {
        & $curl --fail --location --silent --show-error --output "$file.part" $archive.Url
        if ($LASTEXITCODE -ne 0) { throw "Download failed: $($archive.Name)" }
        Move-Item "$file.part" $file
    }
    $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $archive.Sha256) { Remove-Item $file; throw "Checksum mismatch for $($archive.Name): $actual" }
    Write-Output "${file}: ready"
}
