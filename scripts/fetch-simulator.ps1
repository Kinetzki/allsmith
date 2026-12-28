# Builds the simulator that ships beside our programs in .deps/simulator: ngspice, cut down to analog circuits and
# without its ways to start programs, with its license. To build it again, as after a change to this file, delete that
# folder first. Needs the C++ tools of Visual Studio 2022.
$ErrorActionPreference = 'Stop'

$version = '47'
$archive = @{ Name = "ngspice-$version.tar.gz"; Url = "https://downloads.sourceforge.net/project/ngspice/ng-spice-rework/$version/ngspice-$version.tar.gz"; Sha256 = '894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f' }
# The others are for digital circuits, and with them come models that start programs.
$models = 'spice2poly', 'analog', 'xtradev', 'table'

$tar = "$env:SystemRoot\System32\tar.exe"
$curl = "$env:SystemRoot\System32\curl.exe"
$root = Join-Path (Split-Path $PSScriptRoot -Parent) '.deps'
$simulator = Join-Path $root 'simulator'
# A build makes the folder without anything in it.
if (Test-Path (Join-Path $simulator '*')) { Write-Output 'simulator: already present'; exit }
$downloads = Join-Path $root 'downloads'
$source = Join-Path $root 'simulator.build'
# Gets its real name when everything is in it.
$unfinished = Join-Path $root 'simulator.part'
foreach ($folder in $source, $unfinished) { if (Test-Path $folder) { Remove-Item -Recurse -Force $folder } }
New-Item -ItemType Directory -Force $downloads, $source, "$unfinished\bin", "$unfinished\lib\ngspice", "$unfinished\share\ngspice\scripts", "$unfinished\licenses" | Out-Null

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) { throw 'Visual Studio 2022 with its C++ tools is missing' }
# A newer one would want a newer runtime than the installer asks for (D25).
$studio = & $vswhere -latest -products * -version '[17,18)' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $studio) { throw 'Visual Studio 2022 with its C++ tools is missing' }
$msbuild = Join-Path $studio 'MSBuild\Current\Bin\MSBuild.exe'
$dumpbin = Get-ChildItem "$studio\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" | Select-Object -Last 1 -ExpandProperty FullName

$file = Join-Path $downloads $archive.Name
if (-not (Test-Path $file)) {
    & $curl --fail --location --silent --show-error --output "$file.part" $archive.Url
    if ($LASTEXITCODE -ne 0) { throw "Download failed: $($archive.Name)" }
    Move-Item "$file.part" $file
}
$actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -ne $archive.Sha256) { Remove-Item $file; throw "Checksum mismatch for $($archive.Name): $actual" }
& $tar -xf $file -C $source --strip-components 1
if ($LASTEXITCODE -ne 0) { throw "Extraction failed: $($archive.Name)" }

# Each pattern has to be found, so that a new version of ngspice cannot pass by a change in silence.
function Edit-Source($name, $changes) {
    $path = Join-Path $source $name
    $text = [IO.File]::ReadAllText($path)
    foreach ($pattern in $changes.Keys) {
        if ($text -notmatch $pattern) { throw "$name has nothing like $pattern" }
        $text = $text -replace $pattern, $changes[$pattern]
    }
    [IO.File]::WriteAllText($path, $text)
}

# Microsoft's runtime is taken from Windows (D25).
$common = [ordered]@{
    '<RuntimeLibrary>MultiThreaded</RuntimeLibrary>' = '<RuntimeLibrary>MultiThreadedDLL</RuntimeLibrary>'
    '<GenerateDebugInformation>true</GenerateDebugInformation>' = '<GenerateDebugInformation>false</GenerateDebugInformation>'
}
# The archive has the files that bison and flex would make.
$generated = [ordered]@{ '(?s)<CustomBuild Include=.*?</CustomBuild>' = '' }
Edit-Source 'visualc\vngspice.vcxproj' ($common + $generated + [ordered]@{
    '/openmp:llvm ' = ''
    'sndfile\.lib;samplerate\.lib;' = ''
    '(?s)<PostBuildEvent>.*?</PostBuildEvent>' = ''
    # Models in the OSDI format are libraries with programs in them.
    '<ClCompile Include="\.\.\\src\\osdi\\[^"]*" />' = ''
    '<ClCompile Include="\.\.\\src\\spicelib\\parser\\inp2n\.c" />' = ''
})
Edit-Source 'visualc\xspice\cmpp\cmpp.vcxproj' $generated
foreach ($model in $models) { Edit-Source "visualc\xspice\$model.vcxproj" $common }
Edit-Source 'visualc\src\include\ngspice\config.h' ([ordered]@{
    '#define HAVE_LIBSNDFILE\b' = ''
    '#define HAVE_LIBSAMPLERATE\b' = ''
    '#define OSDI 1' = ''
    '#define HAVE_POPEN 1' = "#include <stdlib.h>`n#include <process.h>`n#define system(command) (-1)"
})
# This model reads files.
Edit-Source 'src\xspice\icm\analog\modpath.lst' ([ordered]@{ '(?m)^file_source\r?\n' = '' })
Edit-Source 'visualc\xspice\analog.vcxproj' ([ordered]@{ '<ClCompile Include="icm\\analog\\file_source\\[^"]*" />' = '' })

# Every current has to settle to 1 pA. Beside 50 A rounding alone is more, and then no step is short enough, so over time
# 1 nA is enough after 10 rounds (F72). ngspice chooses the order of its equations by comparing numbers within a column
# only, so a source's current may be worked out where a conductance is a billion times larger, and rounding is all that is
# left of it. Over time, the numbers within a row are compared as well (F73). At rest they are not, because large circuits
# that amplify would then take many times as long.
Edit-Source 'src\maths\sparse\spfactor.c' ([ordered]@{
    '(?m)^static int  FactorComplexMatrix\( MatrixPtr \);' = @'
$0

int spCompareRows = 0;

static RealNumber
LargestInRow( MatrixPtr Matrix, int Row, int Col, int Step )
{
    ElementPtr  pElement;
    RealNumber  Largest = 0.0;

    if (spCompareRows)
        for (pElement = Matrix->FirstInRow[Row]; pElement != NULL; pElement = pElement->NextInRow)
            if (pElement->Col >= Step && pElement->Col != Col)
                Largest = MAX(Largest, ELEMENT_MAG(pElement));
    return Largest;
}
'@
    '(?m)^( +)LargestInCol = FindLargestInCol\(pPivot->NextInCol\);' = @'
$0
$1LargestInCol = MAX(LargestInCol, LargestInRow(Matrix, pPivot->Row, pPivot->Col, Step));
'@
    '(?m)^( +)\(Magnitude > Matrix->RelThreshold \* LargestInCol\) &&' = @'
$0
$1(Magnitude > Matrix->RelThreshold * LargestInRow(Matrix, pElement->Row, pElement->Col, Step)) &&
'@
    '(?m)^( +)else\r?\n +Largest = 0\.0;' = @'
$0
$1Largest = MAX(Largest, LargestInRow(Matrix, Row, Col, Step));
'@
})
Edit-Source 'src\maths\ni\niiter.c' ([ordered]@{
    '(?m)^#include "ngspice/smpdefs\.h"' = @'
$0
extern int spCompareRows;
'@
    '(?m)^( +)error = SMPreorder\([^;]*;' = @'
$1spCompareRows = (ckt->CKTmode & MODETRAN) != 0;
$0
$1spCompareRows = 0;
'@
    '(?m)^( +)ckt->CKTnoncon = NIconvTest\(ckt\);' = @'
$1{
$1    double abstol = ckt->CKTabstol;
$1    if (iterno > 10 && (ckt->CKTmode & MODETRAN))
$1        ckt->CKTabstol = MAX(abstol, 1e-9);
$1    ckt->CKTnoncon = NIconvTest(ckt);
$1    ckt->CKTabstol = abstol;
$1}
'@
})

# Their messages would name folders of this computer.
foreach ($name in 'alloc', 'eno2', 'eno3') { Edit-Source "src\xspice\icm\table\mada\$name.c" @{ '\b__FILE__\b' = "`"$name.c`"" } }

$visual = Join-Path $source 'visualc'
$parsers = @{ "$visual\tmp-bison" = 'src\frontend\parse-bison', 'src\spicelib\parser\inpptree-parser'; "$visual\xspice\cmpp\tmp-bison" = 'src\xspice\cmpp\ifs_yacc', 'src\xspice\cmpp\mod_yacc', 'src\xspice\cmpp\ifs_lex', 'src\xspice\cmpp\mod_lex' }
foreach ($folder in $parsers.Keys) {
    New-Item -ItemType Directory -Force $folder | Out-Null
    foreach ($parser in $parsers[$folder]) { Copy-Item "$source\$parser.c", "$source\$parser.h" $folder -ErrorAction SilentlyContinue }
}

# The computer stays usable meanwhile. What is started from here gets the same priority.
[Diagnostics.Process]::GetCurrentProcess().PriorityClass = 'BelowNormal'
function Build-Project($project, $configuration) {
    $log = Join-Path $source 'build.log'
    & $msbuild "$visual\$project" /nologo /m:1 /v:minimal "/p:Configuration=$configuration" /p:Platform=x64 "/p:SolutionDir=$visual\" /p:PlatformToolset=v143 /p:CL_MPCount=4 | Out-File $log
    if ($LASTEXITCODE -ne 0) {
        Get-Content $log | Select-String ' error ' | Select-Object -Unique -First 10 | Out-String | Write-Output
        throw "Building failed: $project"
    }
}
Build-Project 'xspice\cmpp\cmpp.vcxproj' 'Release'
foreach ($model in $models) { Build-Project "xspice\$model.vcxproj" 'Release' }
Build-Project 'KLU\KLU_COMPLEX.vcxproj' 'Release'
Build-Project 'vngspice.vcxproj' 'console_release'

Copy-Item "$visual\vngspice\console_release.x64\ngspice.exe" "$unfinished\bin"
foreach ($model in $models) { Copy-Item "$visual\codemodels\x64\Release\${model}64.cm" "$unfinished\lib\ngspice\$model.cm" }
Copy-Item "$source\COPYING" "$unfinished\licenses\ngspice.txt"
# Relative to the program. The words that PSpice and LTspice have beyond ngspice's own are understood everywhere.
$loads = $models | ForEach-Object { "codemodel ../lib/ngspice/$_.cm" }
@(
    '* allsmith'
    'set filetype=binary'
    'set ngbehavior=ltpsa'
    'set strict_errorhandling'
) + $loads | Out-File "$unfinished\share\ngspice\scripts\spinit" -Encoding ascii

$usual = 'kernel32|user32|advapi32|psapi|shell32|shlwapi|ntdll|vcruntime140(_1)?|msvcp140|api-ms-win-crt-[a-z0-9-]+'
$starts = '_?w?system|_?w?popen|_w?spawn[lv]p?e?|_w?exec[lv]p?e?|CreateProcess\w*|ShellExecute\w*|WinExec'
foreach ($built in Get-ChildItem $unfinished -Recurse -Include *.exe, *.cm) {
    $imports = & $dumpbin /nologo /imports $built.FullName
    if ($LASTEXITCODE -ne 0) { throw "$($built.Name) cannot be read" }
    $others = $imports | Select-String '^\s+(\S+\.dll)$' | ForEach-Object { $_.Matches[0].Groups[1].Value } | Where-Object { $_ -notmatch "^($usual)\.dll$" }
    if ($others) { throw "$($built.Name) needs libraries of others: $($others -join ', ')" }
    $found = $imports | Select-String -CaseSensitive "^\s+[0-9A-F]+ ($starts)$"
    if ($found) { throw "$($built.Name) can start programs: $($found -join ', ')" }
    $content = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($built.FullName))
    if ($content.Contains($source)) { throw "$($built.Name) has paths of this computer in it" }
}

@"
The simulator of allsmith. allsmith runs it as a program of its own.

It is ngspice $version, built from its source by scripts/fetch-simulator.ps1 of allsmith with these changes:
- without parallel computing, sound and models in the OSDI format
- without the ways to start other programs and without the model filesource, which reads files
- with four of its seven files of additional models: $($models -join ', ')
- over time, a step that has not settled after 10 rounds needs its currents only to 1 nA, not to 1 pA
- over time, the order of the equations is chosen by comparing numbers within a row as well, not only within a column

It takes Microsoft's Visual C++ runtime from Windows.
The source of ngspice is attached to each release of allsmith.

ngspice $version
BSD-3-Clause, with parts under other licenses: licenses/ngspice.txt lists them and has their texts.
lib/ngspice/table.cm is under GPL-2.0-or-later. The text of version 3 is the license of allsmith.
https://ngspice.sourceforge.io
"@ | Out-File (Join-Path $unfinished 'README.txt') -Encoding ascii

if (Test-Path $simulator) { Remove-Item $simulator }
Move-Item $unfinished $simulator
Remove-Item -Recurse -Force $source
Write-Output "simulator: ready (ngspice $version)"
