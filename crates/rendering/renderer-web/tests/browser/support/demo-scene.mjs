// Prints a scene as the window gets it while it runs in a plain browser: a square of 20 mm that lies in the XY plane.
// usage: node --experimental-strip-types demo-scene.mjs <apps/desktop/src>
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const load = (file) => import(pathToFileURL(join(process.argv[2], file)));
const [{ encodeSceneChanges }, { decodeSceneChanges }] = [await load("dev/encodeScene.ts"), await load("shared/ipc/scene.ts")];

const corners = [[0, 0, 0], [20, 0, 0], [20, 20, 0], [0, 0, 0], [20, 20, 0], [0, 20, 0]];
const solid = {
  positions: corners.flat(),
  normals: corners.flatMap(() => [0, 0, 1]),
  faces: [{ start: 0, count: 6 }],
  edgePoints: [],
  edges: [],
};
process.stdout.write(decodeSceneChanges(encodeSceneChanges({}, [{ id: "demo", solid }])).bodies);
