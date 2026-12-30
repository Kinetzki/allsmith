# Builds the renderer for the web view into apps/desktop/src/generated/wasm.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$bindgenVersion = '0.2.130'
$bindgenSha256 = '844d23f1b56097549b936dd2e0d561fadebc1e8c9e985d5068b6b919654104ad'

$tar = "$env:SystemRoot\System32\tar.exe"
$curl = "$env:SystemRoot\System32\curl.exe"
$root = Split-Path $PSScriptRoot -Parent
$bin = Join-Path $root '.deps\bin'
$output = Join-Path $root 'apps\desktop\src\generated\wasm'

function Install-WasmBindgen {
    $name = "wasm-bindgen-$bindgenVersion-x86_64-pc-windows-msvc"
    $downloads = Join-Path $root '.deps\downloads'
    $archive = Join-Path $downloads "$name.tar.gz"
    New-Item -ItemType Directory -Force $downloads, $bin | Out-Null
    & $curl --fail --location --silent --show-error --output $archive "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$bindgenVersion/$name.tar.gz"
    if ($LASTEXITCODE -ne 0) { throw "Download failed: $name" }
    $actual = (Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $bindgenSha256) { Remove-Item $archive; throw "Checksum mismatch for ${name}: $actual" }
    & $tar -xf $archive -C $bin --strip-components 1 "$name/wasm-bindgen.exe"
    if ($LASTEXITCODE -ne 0) { throw "Extraction failed: $name" }
}

function Get-GzipSize($path) {
    $bytes = [System.IO.File]::ReadAllBytes($path)
    $buffer = New-Object System.IO.MemoryStream
    $gzip = New-Object System.IO.Compression.GZipStream($buffer, [System.IO.Compression.CompressionLevel]::Optimal, $true)
    $gzip.Write($bytes, 0, $bytes.Length)
    $gzip.Dispose()
    return $buffer.Length
}

$lock = Get-Content (Join-Path $root 'Cargo.lock') -Raw
if ($lock -notmatch "name = `"wasm-bindgen`"\r?\nversion = `"$([regex]::Escape($bindgenVersion))`"") {
    throw "Cargo.lock does not use wasm-bindgen $bindgenVersion. Update the version and checksum in this script."
}
$bindgen = Join-Path $bin 'wasm-bindgen.exe'
if (-not (Test-Path $bindgen) -or (& $bindgen --version) -ne "wasm-bindgen $bindgenVersion") { Install-WasmBindgen }

$targetDirectory = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
# Small, because the window waits for it, except for our own renderer, which works out much of a picture in every frame.
$buildProfile = @('opt-level="s"', 'package.allsmith-renderer.opt-level=3', 'lto="fat"', 'codegen-units=1', 'panic="abort"', 'strip="debuginfo"') |
    ForEach-Object { '--config', "profile.release.$_" }

Push-Location $root
try {
    # Windows PowerShell drops the inner quotes of native arguments unless they are escaped.
    & cargo build --release --package allsmith-renderer-web --target wasm32-unknown-unknown ($buildProfile -replace '"', '\"')
    if ($LASTEXITCODE -ne 0) { throw 'The WASM build failed' }
    $module = Join-Path $targetDirectory 'wasm32-unknown-unknown\release\allsmith_renderer_web.wasm'
    & $bindgen --target web --remove-name-section --remove-producers-section --out-dir $output $module
    if ($LASTEXITCODE -ne 0) { throw 'wasm-bindgen failed' }
} finally {
    Pop-Location
}

$wasm = Join-Path $output 'allsmith_renderer_web_bg.wasm'
Write-Output ('{0}: {1:N0} bytes, {2:N0} gzipped' -f (Split-Path $wasm -Leaf), (Get-Item $wasm).Length, (Get-GzipSize $wasm))
