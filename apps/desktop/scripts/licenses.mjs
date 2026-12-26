// Collects the licenses of everything that the installer contains besides our own code.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "../../..");
const GPL = "LICENSE";
const LGPL = ".deps/occt/LICENSE_LGPL_21.txt";
const BESIDE_OCCT = ".deps/occt-3rdparty";
const IN_FREEIMAGE = "apps/desktop/scripts/licenses/freeimage";
const FREEIMAGE = /^FreeImage\./;
const FREEIMAGE_SOURCE =
  "https://downloads.sourceforge.net/project/freeimage/Source%20Distribution/3.18.0/FreeImage3180.zip";

/** FreeImage contains these, but its package for Windows leaves their notices out. The texts come from its sources. */
const PARTS_OF_FREEIMAGE = [
  ["JPEG XR Device Porting Kit 1.1", "BSD-2-Clause", `${IN_FREEIMAGE}/jpeg-xr.txt`],
  ["libjpeg 9c", "IJG", `${IN_FREEIMAGE}/libjpeg.txt`],
  ["libpng 1.6.35", "Libpng", `${IN_FREEIMAGE}/libpng.txt`],
  ["LibRaw 0.19.0", "LGPL-2.1-only OR CDDL-1.0", `${IN_FREEIMAGE}/libraw.txt`, LGPL],
  ["LibTIFF 4.0.9", "libtiff", `${IN_FREEIMAGE}/libtiff.txt`],
  ["libwebp 1.0.0", "BSD-3-Clause", `${IN_FREEIMAGE}/libwebp.txt`],
  ["OpenEXR 2.2.1", "BSD-3-Clause", `${IN_FREEIMAGE}/openexr.txt`],
  ["OpenJPEG 2.1.0", "BSD-2-Clause", `${IN_FREEIMAGE}/openjpeg.txt`],
  ["zlib 1.2.11", "Zlib", `${IN_FREEIMAGE}/zlib.txt`],
].map(([name, license, ...texts]) => ({
  files: FREEIMAGE,
  name: `${name} (in FreeImage)`,
  license,
  source: FREEIMAGE_SOURCE,
  texts,
}));

/** What the geometry worker brings along, by the names of its libraries. */
const LIBRARIES = [
  {
    files: /^TK/,
    name: "Open CASCADE Technology 8.0.2",
    license: "LGPL-2.1-only WITH OCCT-exception-1.0",
    source: "https://github.com/Open-Cascade-SAS/OCCT/tree/V8_0_2",
    texts: [LGPL, ".deps/occt/OCCT_LGPL_EXCEPTION.txt"],
  },
  {
    // Built without the parts that would put it under the GPL.
    files: /^(avcodec|avformat|avutil|swscale)-/,
    name: "FFmpeg 3.3.4",
    license: "LGPL-2.1-or-later",
    source: "https://ffmpeg.org/releases/ffmpeg-3.3.4.tar.xz",
    texts: [LGPL],
  },
  {
    files: FREEIMAGE,
    name: "FreeImage 3.18.0",
    license: "FreeImage OR GPL-2.0-only OR GPL-3.0-only",
    source: FREEIMAGE_SOURCE,
    texts: [`${BESIDE_OCCT}/freeimage-3.18.0-x64/license-fi.txt`, GPL, `${IN_FREEIMAGE}/parts.txt`],
  },
  ...PARTS_OF_FREEIMAGE,
  {
    files: /^freetype\./,
    name: "FreeType 2.13.3",
    license: "FTL OR GPL-2.0-or-later",
    source: "https://download.savannah.gnu.org/releases/freetype/freetype-2.13.3.tar.xz",
    texts: [`${BESIDE_OCCT}/freetype-2.13.3-x64/LICENSE.TXT`, GPL],
  },
  {
    files: /^jemalloc\./,
    name: "jemalloc 5.3.0",
    license: "BSD-2-Clause",
    source: "https://github.com/jemalloc/jemalloc/tree/5.3.0",
    texts: [`${BESIDE_OCCT}/jemalloc-vc14-64/share/jemalloc/copyright`],
  },
  {
    files: /^openvr_api\./,
    name: "OpenVR 1.14.15",
    license: "BSD-3-Clause",
    source: "https://github.com/ValveSoftware/openvr/tree/v1.14.15",
    texts: ["apps/desktop/scripts/licenses/openvr.txt"],
  },
  {
    files: /^tbb/,
    name: "oneTBB 2021.13.0",
    license: "Apache-2.0",
    source: "https://github.com/uxlfoundation/oneTBB/tree/v2021.13.0",
    texts: [`${BESIDE_OCCT}/tbb-2021.13.0-x64/LICENSE.txt`],
  },
];

/** What the Java archive of the automatic router contains. */
const IN_ROUTER = [
  ["Freerouting 2.6.0", "GPL-3.0-only", "freerouting/freerouting/tree/v2.6.0", "freerouting.txt"],
  ["Apache Log4j 2.26.1", "Apache-2.0", "apache/logging-log4j2/tree/rel/2.26.1", "log4j.txt", "log4j-notice.txt"],
  ["SLF4J 2.0.20", "MIT", "qos-ch/slf4j/tree/v_2.0.20", "slf4j.txt"],
  ["Gson 2.15.0", "Apache-2.0", "google/gson/tree/gson-parent-2.15.0", "gson.txt"],
  [
    "Apache Commons Numbers 1.3",
    "Apache-2.0",
    "apache/commons-numbers/tree/rel/commons-numbers-1.3",
    "commons-numbers.txt",
    "commons-numbers-notice.txt",
  ],
  ["JTS Topology Suite 1.20.0", "EPL-2.0 OR BSD-3-Clause", "locationtech/jts/tree/1.20.0", "jts.txt"],
].map(([name, license, source, ...texts]) => ({
  name: `${name} (in the router)`,
  license,
  source: `https://github.com/${source}`,
  texts: texts.map((text) => `.deps/router/licenses/${text}`),
}));
const LEGAL_OF_JAVA = ".deps/router/runtime/legal/java.base";

const KICAD_LIBRARIES = "https://gitlab.com/kicad/libraries";
const OTHERS = [
  ...IN_ROUTER,
  {
    name: "OpenJDK 25.0.5.1+2 (in the router)",
    license: "GPL-2.0-only WITH Classpath-exception-2.0",
    source: "https://github.com/adoptium/jdk25u/tree/jdk-25.0.5.1+2",
    texts: ["LICENSE", "ASSEMBLY_EXCEPTION", "ADDITIONAL_LICENSE_INFO"].map((name) => `${LEGAL_OF_JAVA}/${name}`),
  },
  {
    name: "ngspice 47",
    license: "BSD-3-Clause, with parts under LGPL-2.1-or-later, GPL-2.0-or-later and MIT",
    source: "https://downloads.sourceforge.net/project/ngspice/ng-spice-rework/47/ngspice-47.tar.gz",
    texts: [".deps/simulator/licenses/ngspice.txt", GPL],
  },
  {
    name: "KiCad symbol and footprint libraries 10.0.8",
    license: "CC-BY-SA-4.0 with an exception for designs",
    source: `${KICAD_LIBRARIES}/kicad-symbols/-/tree/10.0.8 and ${KICAD_LIBRARIES}/kicad-footprints/-/tree/10.0.8`,
    texts: ["apps/desktop/scripts/licenses/kicad-libraries.txt"],
  },
  {
    name: "DejaVu Sans Condensed 2.37",
    license: "Bitstream-Vera",
    source: "https://dejavu-fonts.github.io",
    texts: ["crates/drawings/drawing-exporter/assets/DejaVuSansCondensed-LICENSE.txt"],
  },
  {
    // The crate webview2-com-sys links it into the app without passing its license on.
    name: "Microsoft WebView2 loader",
    license: "BSD-3-Clause",
    source: "https://www.nuget.org/packages/Microsoft.Web.WebView2",
    texts: ["apps/desktop/scripts/licenses/webview2.txt"],
  },
];

const INTRODUCTION = `allsmith contains the work of others: name, license and source.
The sources of Open CASCADE Technology, FFmpeg, FreeImage, Freerouting, OpenJDK and ngspice are also attached to each
release of allsmith.
The license texts follow below, each with everything that comes under it.
Those of the Rust standard library are in rust-standard-library.html, and those of what OpenJDK contains from others are
in the folder router/runtime/legal beside the app.`;
const RULE = "=".repeat(80);

const ask = (program, ...args) => execFileSync(program, args, { cwd: root, encoding: "utf8", maxBuffer: 2 ** 28 }).trim();
const read = (path) => readFileSync(resolve(root, path), "utf8").replaceAll("\r\n", "\n").trim();

/** Also those of code that a package contains from somewhere else, but not the settings of a license checker. */
const textsIn = (folder) =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)(?!.*\.toml$)/i.test(entry.name))
    .map((entry) => read(join(entry.parentPath, entry.name)));

function reachable(start, next) {
  const found = new Set(start);
  for (const one of found) for (const other of next(one)) found.add(other);
  return [...found];
}

/** Cargo names the kind only for what is needed by tests and build scripts. */
const isShipped = ({ dep_kinds }) => dep_kinds.some(({ kind }) => kind === null);

function crates(target, programs) {
  const flags = ["--format-version", "1", "--locked", "--filter-platform", target];
  const { packages, resolve: graph } = JSON.parse(ask("cargo", "metadata", ...flags));
  const byId = new Map(packages.map((one) => [one.id, one]));
  const needs = new Map(graph.nodes.map(({ id, deps }) => [id, deps.filter(isShipped).map(({ pkg }) => pkg)]));
  const start = programs.map((program) => packages.find(({ name, source }) => name === program && !source).id);
  return reachable(start, (id) => needs.get(id))
    .map((id) => byId.get(id))
    .filter(({ source }) => source)
    .map(({ name, version, license, manifest_path }) => ({
      name: `${name} ${version}`,
      license,
      source: `https://crates.io/crates/${name}/${version}`,
      texts: textsIn(dirname(manifest_path)),
    }));
}

function pagePackages() {
  const app = join(root, "apps/desktop");
  const folderOf = (name) => join(app, "node_modules", name);
  const manifest = (folder) => JSON.parse(read(join(folder, "package.json")));
  const needs = (folder) => Object.keys(manifest(folder).dependencies ?? {});
  return reachable(needs(app), (name) => needs(folderOf(name))).map((name) => {
    const { version, license } = manifest(folderOf(name));
    const source = `https://www.npmjs.com/package/${name}/v/${version}`;
    return { name: `${name} ${version}`, license, source, texts: textsIn(folderOf(name)) };
  });
}

/** Stops the build when something ships whose license is unknown or whose text has disappeared. */
export function collectLicenses(output, libraries) {
  const unlisted = libraries.filter((library) => !LIBRARIES.some(({ files }) => files.test(library)));
  if (unlisted.length) throw new Error(`Add the licenses of these libraries to licenses.mjs: ${unlisted.join(", ")}`);
  const shipped = LIBRARIES.filter(({ files }) => libraries.some((library) => files.test(library)));
  const packages = [
    ...pagePackages(),
    ...crates("x86_64-pc-windows-msvc", ["allsmith-desktop", "kernel-worker", "cad-mcp"]),
    ...crates("wasm32-unknown-unknown", ["allsmith-renderer-web"]),
  ].sort((a, b) => a.name.localeCompare(b.name, "en"));
  const components = [...[...shipped, ...OTHERS].map((one) => ({ ...one, texts: one.texts.map(read) })), ...packages];

  const list = new Set();
  const texts = new Map();
  for (const { name, license, source, texts: own } of components) {
    if (!license && !own.length) throw new Error(`${name} does not say under which license it is.`);
    const missing = own.length ? "" : " | its package contains no license text";
    list.add(`${name} | ${license ?? "see below"} | ${source}${missing}`);
    for (const text of own) texts.set(text, (texts.get(text) ?? new Set()).add(name));
  }
  const sections = [...texts].map(([text, names]) => `${RULE}\n${[...names].join(", ")}\n${RULE}\n\n${text}`);

  mkdirSync(output, { recursive: true });
  writeFileSync(join(output, "third-party.txt"), [INTRODUCTION, [...list].join("\n"), ...sections].join("\n\n") + "\n");
  const ofRust = join(ask("rustc", "--print", "sysroot"), "share/doc/rust/COPYRIGHT-library.html");
  copyFileSync(ofRust, join(output, "rust-standard-library.html"));
  return list.size;
}
