# Downloads KiCad's symbols and footprints in a pinned version, checks them, and packs them into .deps/library.
# To pack them again, as after a change to the reader, delete that folder and run this once more. A change to the
# format of the packed file is noticed.
$ErrorActionPreference = 'Stop'

$tag = '10.0.8'
# The hash of a commit covers every file in it, and does not depend on how a server packs them.
$repositories = @(
    @{ Name = 'kicad-symbols'; Commit = '45efbd93be87e365a21d743daf9b8a07e6414df6' }
    @{ Name = 'kicad-footprints'; Commit = 'a337146e090931ad1176e20ed0b7100990fac5fa' }
)

$root = Split-Path $PSScriptRoot -Parent
$downloads = Join-Path $root '.deps\downloads'
$library = Join-Path $root '.deps\library'
$marker = Join-Path $library '.complete'
$source = Join-Path $root 'crates\library\part-library\src\packed.rs'
$format = (Select-String -Path $source -Pattern 'const FORMAT: u32 = (\d+)').Matches[0].Groups[1].Value
if ((Test-Path $marker) -and (Get-Content $marker) -eq $format) { Write-Output 'library: already present'; exit }
New-Item -ItemType Directory -Force $downloads, $library | Out-Null

function Test-Repository($folder, $commit) {
    if (-not (Test-Path $folder)) { return $false }
    if ((& git -C $folder rev-parse HEAD) -ne $commit) { return $false }
    # Files are missing after a download that was broken off.
    return -not (& git -C $folder status --porcelain)
}

foreach ($repository in $repositories) {
    $target = Join-Path $downloads $repository.Name
    if (-not (Test-Repository $target $repository.Commit)) {
        if (Test-Path $target) { Remove-Item -Recurse -Force $target }
        & git -c advice.detachedHead=false clone --quiet --depth 1 --branch $tag --config core.autocrlf=false --config core.longpaths=true "https://gitlab.com/kicad/libraries/$($repository.Name).git" $target
        if ($LASTEXITCODE -ne 0) { throw "Download failed: $($repository.Name)" }
        if (-not (Test-Repository $target $repository.Commit)) { throw "Checksum mismatch for $($repository.Name)" }
    }
    Write-Output "$($repository.Name): ready ($tag)"
}

Push-Location $root
try {
    & cargo run --release --package allsmith-part-library --bin pack-library -- (Join-Path $downloads 'kicad-symbols') (Join-Path $downloads 'kicad-footprints') (Join-Path $library 'kicad.parts')
    if ($LASTEXITCODE -ne 0) { throw 'Packing failed' }
} finally {
    Pop-Location
}
Set-Content -Path $marker -Value $format
Write-Output "library: ready ($tag)"
