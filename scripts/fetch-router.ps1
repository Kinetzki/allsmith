# Builds the router that ships beside our programs in .deps/router: Freerouting and a Java runtime for it, both cut down
# to what its command line needs, with their licenses. To build it again, as after a change to this file, delete that
# folder first.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$version = '2.6.0'
$java = '25.0.5.1+2'
$modules = 'java.base,java.desktop,java.logging,java.management,java.naming,java.net.http,java.xml'

$github = 'https://github.com'
$raw = 'https://raw.githubusercontent.com'
$archive = @{ Name = "freerouting-$version.jar"; Url = "$github/freerouting/freerouting/releases/download/v$version/freerouting-$version.jar"; Sha256 = 'a2929fe37767a71d119f52ac99a1615a9aa2b0538742fa514ddafd72a7785729' }
$jdk = @{ Name = "temurin-jdk-$java-windows-x64.zip"; Url = "$github/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jdk_x64_windows_hotspot_25.0.5.1_2.zip"; Sha256 = '849d380ab0a64d9098e7d3a2de28beb73841c3b255c8284f019ccd8748c5eb5b' }

# Freerouting and the libraries in "cliRuntimeClasspath" of its build.gradle. The archive has many more.
$parts = @(
    @{
        Name = "Freerouting $version"; License = 'GPL-3.0-only'; Source = "$github/freerouting/freerouting/tree/v$version"
        Files = 'app/freerouting/|(application|log4j2\.component)\.properties$|log4j2\.xml$|META-INF/MANIFEST\.MF$'
        Texts = @(@{ Name = 'freerouting.txt'; Url = "$raw/freerouting/freerouting/v$version/LICENSE"; Sha256 = 'e1c0ad728983d8a57335e52cf1064f1affd1d454173d8cebd3ed8b4a72b48704' })
    }
    @{
        Name = 'Apache Log4j 2.26.1'; License = 'Apache-2.0'; Source = "$github/apache/logging-log4j2/tree/rel/2.26.1"
        Files = 'org/apache/logging/|META-INF/org/apache/logging/|META-INF/services/org\.apache\.logging\.'
        Texts = @(
            @{ Name = 'log4j.txt'; Url = "$raw/apache/logging-log4j2/rel/2.26.1/LICENSE.txt"; Sha256 = 'e118ad8e5f2d3c71f0e7d6202d5829e7580ccd9e3609a546c692788e657afbe2' }
            @{ Name = 'log4j-notice.txt'; Url = "$raw/apache/logging-log4j2/rel/2.26.1/NOTICE.txt"; Sha256 = '69d5cba12ff92af30f8696db0bf96da7280167bf2e72e1873b894071b2a87d20' }
        )
    }
    @{
        Name = 'SLF4J 2.0.20'; License = 'MIT'; Source = "$github/qos-ch/slf4j/tree/v_2.0.20"
        Files = 'org/slf4j/|META-INF/services/org\.slf4j\.'
        Texts = @(@{ Name = 'slf4j.txt'; Url = "$raw/qos-ch/slf4j/v_2.0.20/LICENSE.txt"; Sha256 = '6fbe2eaf44b193b8a40eed9208f52848572224ad8d7672dd09418aa174847e73' })
    }
    @{
        Name = 'Gson 2.15.0'; License = 'Apache-2.0'; Source = "$github/google/gson/tree/gson-parent-2.15.0"
        Files = 'com/google/gson/'
        Texts = @(@{ Name = 'gson.txt'; Url = "$raw/google/gson/gson-parent-2.15.0/LICENSE"; Sha256 = 'cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30' })
    }
    @{
        Name = 'Apache Commons Numbers 1.3'; License = 'Apache-2.0'; Source = "$github/apache/commons-numbers/tree/rel/commons-numbers-1.3"
        Files = 'org/apache/commons/numbers/'
        Texts = @(
            @{ Name = 'commons-numbers.txt'; Url = "$raw/apache/commons-numbers/rel/commons-numbers-1.3/LICENSE"; Sha256 = '4d4b3a82608fb93fba1a42e825185f4315e07f2c59fc0e65cff765efaf0ce91a' }
            @{ Name = 'commons-numbers-notice.txt'; Url = "$raw/apache/commons-numbers/rel/commons-numbers-1.3/NOTICE"; Sha256 = 'e8cfd91c3dba359714563f82f01edca2e99ccf0dd5766b03872cf0a536aa7e05' }
        )
    }
    @{
        Name = 'JTS Topology Suite 1.20.0'; License = 'EPL-2.0 OR BSD-3-Clause'; Source = "$github/locationtech/jts/tree/1.20.0"
        Files = 'org/locationtech/jts/'
        Texts = @(@{ Name = 'jts.txt'; Url = "$raw/locationtech/jts/1.20.0/LICENSE_EDLv1.txt"; Sha256 = 'e67a91b5489cd78292d2654f1b587fe68296e28df7c766b9b675614fbdce4fd1' })
    }
)

$tar = "$env:SystemRoot\System32\tar.exe"
$curl = "$env:SystemRoot\System32\curl.exe"
$root = Join-Path (Split-Path $PSScriptRoot -Parent) '.deps'
$router = Join-Path $root 'router'
# A build makes the folder without anything in it.
if (Test-Path (Join-Path $router '*')) { Write-Output 'router: already present'; exit }
$downloads = Join-Path $root 'downloads'
# Gets its real name when everything is in it.
$unfinished = Join-Path $root 'router.part'
if (Test-Path $unfinished) { Remove-Item -Recurse -Force $unfinished }
$licenses = Join-Path $unfinished 'licenses'
New-Item -ItemType Directory -Force $downloads, $licenses | Out-Null

function Get-Download($wanted) {
    $file = Join-Path $downloads $wanted.Name
    if (-not (Test-Path $file)) {
        & $curl --fail --location --silent --show-error --output "$file.part" $wanted.Url
        if ($LASTEXITCODE -ne 0) { throw "Download failed: $($wanted.Name)" }
        Move-Item "$file.part" $file
    }
    $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $wanted.Sha256) { Remove-Item $file; throw "Checksum mismatch for $($wanted.Name): $actual" }
    $file
}

function Copy-Entries($from, $to, $wanted) {
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $whole = [IO.Compression.ZipFile]::OpenRead($from)
    $cut = [IO.Compression.ZipFile]::Open($to, 'Create')
    try {
        foreach ($entry in $whole.Entries) {
            if (-not $entry.Name -or $entry.FullName -notmatch $wanted) { continue }
            $copy = $cut.CreateEntry($entry.FullName)
            $copy.LastWriteTime = $entry.LastWriteTime
            $source = $entry.Open()
            $target = $copy.Open()
            $source.CopyTo($target)
            $target.Dispose()
            $source.Dispose()
        }
    } finally {
        $cut.Dispose()
        $whole.Dispose()
    }
}

$files = '^(' + (($parts | ForEach-Object { $_.Files }) -join '|') + ')'
Copy-Entries (Get-Download $archive) (Join-Path $unfinished 'freerouting.jar') $files

$whole = Join-Path $unfinished 'jdk'
New-Item -ItemType Directory $whole | Out-Null
& $tar -xf (Get-Download $jdk) -C $whole --strip-components 1
if ($LASTEXITCODE -ne 0) { throw "Extraction failed: $($jdk.Name)" }
& "$whole\bin\jlink.exe" --add-modules $modules --strip-java-debug-attributes --no-header-files --no-man-pages --output (Join-Path $unfinished 'runtime')
if ($LASTEXITCODE -ne 0) { throw 'The runtime could not be built' }
Remove-Item -Recurse -Force $whole
# Microsoft's terms for its C++ runtime do not go together with the GPL, so the user has it from Microsoft.
Get-ChildItem "$unfinished\runtime\bin\*" -Include 'api-ms-win-*.dll', 'ucrtbase.dll', 'msvcp140*.dll', 'vcruntime140*.dll' | Remove-Item
$others = Get-ChildItem "$unfinished\runtime" -Recurse -Include *.dll, *.exe | Where-Object { $_.VersionInfo.CompanyName -ne 'Eclipse Adoptium' }
if ($others) { throw "The runtime has files of others: $($others.Name -join ', ')" }

$list = foreach ($part in $parts) {
    foreach ($text in $part.Texts) { Copy-Item (Get-Download $text) (Join-Path $licenses $text.Name) }
    $names = ($part.Texts | ForEach-Object { "licenses/$($_.Name)" }) -join ', '
    "$($part.Name)`r`n$($part.License)`r`n$($part.Source)`r`n$names`r`n"
}
@"
The automatic router of allsmith. allsmith runs it as a program of its own.

Both parts were cut down on 2026-12-24 by scripts/fetch-router.ps1 of allsmith:
- freerouting.jar is $($archive.Name) from Freerouting's release $version without the libraries that its
  command line does not need. The remaining files are unchanged.
- runtime was made with jlink from the JDK $java of Eclipse Temurin. It has only the modules
  $($modules -replace ',', ', '), and it lacks
  Microsoft's Visual C++ runtime, which it takes from Windows.

The sources of Freerouting and OpenJDK are attached to each release of allsmith.

freerouting.jar contains:

$($list -join "`r`n")
runtime contains:

OpenJDK $java, built by Eclipse Temurin
GPL-2.0-only WITH Classpath-exception-2.0
$github/adoptium/jdk25u/tree/jdk-$java
runtime/legal, also for the parts of others in it
"@ | Out-File (Join-Path $unfinished 'README.txt') -Encoding ascii

if (Test-Path $router) { Remove-Item $router }
Move-Item $unfinished $router
Write-Output "router: ready (Freerouting $version, Java $java)"
