# Downloads the pinned OCCT Windows binaries into .deps/ and verifies their checksums.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$tag = 'V8_0_2'
$packages = @(
    @{ Name = 'opencascade-release-no-pch.zip'; Folder = 'occt'; Sha256 = '1c9ea17bc464b7041db483d4ddec4bd7618d0058381e4d54083b1a9d383d1fd4' }
    @{ Name = '3rdparty-vc14-64.zip'; Folder = 'occt-3rdparty'; Sha256 = '41e25470eabc3a9768de5c4b9285ddabe7cd89044d933df98575f8f890897e3a' }
)

$tar = "$env:SystemRoot\System32\tar.exe"
$curl = "$env:SystemRoot\System32\curl.exe"
$root = Join-Path (Split-Path $PSScriptRoot -Parent) '.deps'
$downloads = Join-Path $root 'downloads'
New-Item -ItemType Directory -Force $downloads | Out-Null

foreach ($package in $packages) {
    $target = Join-Path $root $package.Folder
    $marker = Join-Path $target '.complete'
    if (Test-Path $marker) { Write-Output "$($package.Folder): already present"; continue }
    New-Item -ItemType Directory -Force $target | Out-Null

    $zip = Join-Path $downloads $package.Name
    if (-not (Test-Path $zip)) {
        & $curl --fail --location --silent --show-error --output "$zip.part" "https://github.com/Open-Cascade-SAS/OCCT/releases/download/$tag/$($package.Name)"
        if ($LASTEXITCODE -ne 0) { throw "Download failed: $($package.Name)" }
        Move-Item "$zip.part" $zip
    }
    $actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $package.Sha256) { Remove-Item $zip; throw "Checksum mismatch for $($package.Name): $actual" }

    & $tar -xf $zip -C $target
    if ($LASTEXITCODE -ne 0) { throw "Extraction failed: $($package.Name)" }
    # Some release assets wrap a second zip that holds the actual folders.
    Get-ChildItem $target -Filter '*.zip' | ForEach-Object {
        & $tar -xf $_.FullName -C $target --strip-components 1
        if ($LASTEXITCODE -ne 0) { throw "Extraction failed: $($_.Name)" }
        Remove-Item $_.FullName
    }
    New-Item -ItemType File $marker | Out-Null
    Write-Output "$($package.Folder): ready ($tag)"
}
