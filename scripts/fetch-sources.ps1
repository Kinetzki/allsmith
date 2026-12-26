# Downloads the sources that belong to every release into .deps/sources and verifies their checksums. The licenses of
# OCCT, FFmpeg, FreeImage, Freerouting, OpenJDK and parts of ngspice want them offered together with the installer, which
# contains them.
$ErrorActionPreference = 'Stop'

$archives = @(
    @{ Name = 'OCCT-8.0.2.tar.gz'; Url = 'https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/V8_0_2.tar.gz'; Sha256 = '4b3ecaa559cd4f772a8a763668ca692bf79a36b05c41e8871139eb8d4625de9c' }
    @{ Name = 'ffmpeg-3.3.4.tar.xz'; Url = 'https://ffmpeg.org/releases/ffmpeg-3.3.4.tar.xz'; Sha256 = '98b97e1b908dfeb6aeb6d407e5a5eacdfc253a40c2d195f5867ed2d1d46ea957' }
    @{ Name = 'FreeImage-3.18.0.zip'; Url = 'https://downloads.sourceforge.net/project/freeimage/Source%20Distribution/3.18.0/FreeImage3180.zip'; Sha256 = 'f41379682f9ada94ea7b34fe86bf9ee00935a3147be41b6569c9605a53e438fd' }
    @{ Name = 'ngspice-47.tar.gz'; Url = 'https://downloads.sourceforge.net/project/ngspice/ng-spice-rework/47/ngspice-47.tar.gz'; Sha256 = '894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f' }
    @{ Name = 'openjdk-25.0.5.1+2.tar.gz'; Url = 'https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jdk-sources_25.0.5.1_2.tar.gz'; Sha256 = '3fb4af3a690f6c0f47462f3f813a8f09dc4a237f0c6ab462a764f15bc15313a7' }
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

# The archive that GitHub offers for Freerouting has more than 1 GB, because of boards and scripts for its tests. The
# program is built without them.
$commit = 'aa7d6c0a0dc8b2e861fe20a501839ac5a6a79519'
$file = Join-Path $sources 'freerouting-2.6.0.tar.gz'
if (-not (Test-Path $file)) {
    $clone = Join-Path $sources 'freerouting'
    if (Test-Path $clone) { Remove-Item -Recurse -Force $clone }
    & git clone --quiet --depth 1 --branch v2.6.0 --filter=blob:none --no-checkout --config advice.detachedHead=false --config core.autocrlf=false --config core.longpaths=true https://github.com/freerouting/freerouting.git $clone
    if ($LASTEXITCODE -ne 0) { throw 'Download failed: Freerouting' }
    # The hash of a commit covers every file in it.
    if ((& git -C $clone rev-parse HEAD) -ne $commit) { throw 'Checksum mismatch for Freerouting' }
    & git -C $clone sparse-checkout set --no-cone '/*' '!/scripts/' '!/integrations/' '!/fixtures/'
    & git -C $clone checkout --quiet
    if ($LASTEXITCODE -ne 0) { throw 'Download failed: Freerouting' }
    & git -C $clone archive --prefix=freerouting-2.6.0/ --output "$file.part.tar.gz" HEAD ':(exclude)scripts' ':(exclude)integrations' ':(exclude)fixtures'
    if ($LASTEXITCODE -ne 0) { throw 'Packing failed: Freerouting' }
    Move-Item "$file.part.tar.gz" $file
    Remove-Item -Recurse -Force $clone
}
Write-Output "${file}: ready"
