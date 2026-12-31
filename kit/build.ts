// Builds the models of this game, `assets/household-kit`, from the Blender recipes beside this file:
//
//   ASSET_TOOLING_BLENDER=<blender> bun kit/build.ts [--review]
//
// The recipes, the bodies and the finished models live here. asset-tooling is only the tool: a checkout of it
// (`$ASSET_TOOLING`, or the one beside this repository) runs Blender and writes the bundle. It also needs `ktx`.
// `--review` draws the sheets of all pieces and movements into `target/kit/review`.
import path from "node:path";
import { cp, mkdir, readFile, readdir, rm } from "node:fs/promises";

const here = import.meta.dirname, repository = path.join(here, "..");
const tooling = path.resolve(process.env.ASSET_TOOLING ?? path.join(repository, "../asset-tooling"));
const work = path.join(repository, "target/kit"), finished = path.join(repository, "assets/household-kit");
const tool = (file: string) => import(path.join(tooling, file));
const [{ GLTF_RESOURCES_BUNDLE_PROFILE }, { storeAssetObject }, { configuredBlenderVersion }, { blenderScriptSpec }, { sha256Bytes }, bundle, gltf, transform] = await Promise.all([
  tool("src/asset-bundle.ts"), tool("src/asset-store.ts"), tool("src/blender-recipe-source.ts"), tool("src/blender-script-spec.ts"), tool("src/hash.ts"), tool("src/kit-bundle.ts"),
  // The very copies the tool itself uses.
  ...["@gltf-transform/core", "@gltf-transform/functions"].map((name) => import(Bun.resolveSync(name, path.join(tooling, "src")))),
]);
const { buildKitPart, documentBounds, exportKitBundle, ktx2Assets, triangles } = bundle;

const FIGURES = { woman: "Superhero_Female_FullBody", man: "Superhero_Male_FullBody", child: "Superhero_Male_FullBody" };
/** The most triangles of a piece, by the start of its name; the longest start counts. A room is seen from 6 to 20 m. */
const TRIANGLES: Record<string, number> = {
  "": 3000, wall: 20, floor: 600, bed: 8000, sofa: 6000, armchair: 4500, bookshelf: 7500, shower: 8000, "garden.tree": 9000, "garden.hedge": 3500, prop: 900,
  piano: 4500, desk: 3800, "game-table": 3500, "stove.tiled": 5500, "vegetable-bed": 7000, "apple-tree": 5000,
  person: 3000, "person.woman.skin": 4800, "person.man.skin": 4800, "person.child.skin": 4800,
};
/** What the kit may weigh, in megabytes. */
const HEAVY = 14;

type Files = Record<string, Uint8Array>;
const blenderVersion = await configuredBlenderVersion();
const shapes = JSON.parse(await readFile(path.join(repository, "assets/household-kit.shapes.json"), "utf8"));
const recipe = (name: string) => readFile(path.join(here, "recipes", name));
const [things, people, common] = await Promise.all([recipe("household_kit.py"), recipe("household_people.py"), readFile(path.join(tooling, "adapters/blender/kit_common.py"))]);

/** One run of Blender, which writes every piece of its part as a node of one file. `inputs` names the files a recipe reads. */
function run(part: string, script: string, inputs: Record<string, string>, files: Files, parameters: object) {
  console.error(`[kit] ${part}`);
  const spec = Object.fromEntries(Object.entries({ script, ...inputs }).map(([name, file]) => [name, { path: file, sha256: sha256Bytes(files[file]!) }]));
  return buildKitPart(work, {
    workspace: path.join(work, "pieces", part), files, use: "source", allowedValidatorWarnings: part in FIGURES ? ["NODE_SKINNED_MESH_NON_ROOT"] : [],
    spec: blenderScriptSpec({ assetId: `household-kit.kit.${part}`, inputs: spec, blenderVersion, arguments: { schemaVersion: 1, ...parameters }, output: "household.glb", reproducibility: "approximate" }),
  });
}

/** The run's document with only the piece's node left, with its joints, and movements only where they belong. */
async function onlyPiece(io: any, bytes: Uint8Array, piece: string) {
  const document = (await io.readBinary(bytes)).setLogger(new gltf.Logger(gltf.Logger.Verbosity.WARN));
  let found = 0;
  for (const node of document.getRoot().listNodes()) {
    if (!node.getMesh()) continue;
    if (node.getName() !== piece) node.dispose();
    else {
      found += 1;
      // A skinned mesh goes where its joints are: at the root nobody takes it for moved by its parents.
      if (node.getSkin()) document.getRoot().listScenes()[0].addChild(node);
    }
  }
  if (found !== 1) throw new Error(`the recipe wrote ${found} nodes named '${piece}'`);
  if (!piece.endsWith(".clips")) {
    for (const animation of document.getRoot().listAnimations()) {
      for (const part of [...animation.listChannels(), ...animation.listSamplers()]) part.dispose();
      animation.dispose();
    }
  }
  await document.transform(transform.prune({ keepAttributes: true, keepSolidTextures: true, keepLeaves: true }));
  return document;
}

/** What is bumped into is what is seen: a piece stays inside its half-metre cells, but for a fringe or a leaf. */
function fits(name: string, document: any) {
  const most = TRIANGLES[Object.keys(TRIANGLES).filter((start) => name.startsWith(start)).sort((a, b) => b.length - a.length)[0]!]!;
  if (triangles(document) > most) throw new Error(`${name} has ${triangles(document)} triangles, more than its ${most}`);
  const shape = shapes.objects[name];
  if (!shape || !["floor", "rug"].includes(shape.stands)) return;
  const { min, max } = documentBounds(document);
  for (const [axis, cells] of [[0, shape.footprint[0]], [2, shape.footprint[1]]] as const) {
    if (max[axis] > cells / 4 + 0.1 || min[axis] < -cells / 4 - 0.1) throw new Error(`${name} does not keep to its floor along ${"xyz"[axis]}`);
  }
  if (min[1] < -0.011 || max[1] > shape.height + 0.35) throw new Error(`${name} is not as high as its shape says`);
}

await mkdir(work, { recursive: true });
const thing = { "household_kit.py": things, "kit_common.py": common };
const runs = await Promise.all([
  ...["house", "pastimes"].map((part) => run(part, "household_kit.py", { common: "kit_common.py" }, thing, { part })),
  ...Object.entries(FIGURES).map(async ([figure, body]) => {
    const [model, data] = await Promise.all(["gltf", "bin"].map((extension) => readFile(path.join(here, "bodies", `${body}.${extension}`))));
    const files = { ...thing, "household_people.py": people, "body.gltf": model!, "body.bin": data! };
    return run(figure, "household_people.py", { kit: "household_kit.py", common: "kit_common.py", body: "body.gltf", bodyData: "body.bin" }, files, { figure });
  }),
]);

const io = new gltf.NodeIO(), names: string[] = [], assets: unknown[] = [];
for (const { document: whole, observations } of runs) {
  const bytes = await io.writeBinary(whole);
  for (const { name } of observations.pieces) {
    const document = await onlyPiece(io, bytes, name);
    fits(name, document);
    names.push(name);
    assets.push((await storeAssetObject(work, { bytes: await io.writeBinary(document), kind: "scene", mediaType: "model/gltf-binary" })).asset);
  }
}
for (const name of Object.keys(shapes.objects)) if (!names.includes(name)) throw new Error(`no piece for the shape '${name}'`);

console.error("[kit] textures and bundle");
const delivered = await ktx2Assets(work, "household-kit", assets);
await rm(path.join(work, "bundle"), { recursive: true, force: true });
const { bundleDir, tarByteLength } = await exportKitBundle(work, {
  tarName: "household-kit.kit.tar",
  invocation: { parameters: { profile: GLTF_RESOURCES_BUNDLE_PROFILE, assets: names.map((name) => ({ key: `household-kit.kit.${name}`, variant: "default" })) }, inputs: { assets: delivered, attachments: [] } },
});
if (tarByteLength > HEAVY * 1e6) throw new Error(`the kit weighs ${tarByteLength} bytes, more than ${HEAVY} MB`);

// Files are named by their contents, so what has not changed stays as it is.
const before = new Set(await readdir(path.join(finished, "resources")).catch(() => []));
await rm(finished, { recursive: true, force: true });
await cp(bundleDir, finished, { recursive: true });
await cp(path.join(work, "export.ref.json"), path.join(finished, "export.ref.json"));
const after = await readdir(path.join(finished, "resources"));
console.error(`[kit] ${names.length} pieces, ${(tarByteLength / 1e6).toFixed(1)} MB, ${after.filter((name) => !before.has(name)).length} of ${after.length} files new, in ${finished}`);

if (process.argv.includes("--review")) {
  const blender = process.env.ASSET_TOOLING_BLENDER;
  if (!blender) throw new Error("--review needs ASSET_TOOLING_BLENDER");
  const drawn = Bun.spawnSync([blender, "-b", "--factory-startup", "-P", path.join(here, "recipes/household_kit_review.py"), "--", path.join(work, "pieces"), path.join(work, "review")], { stdout: "ignore", stderr: "inherit" });
  if (drawn.exitCode !== 0) throw new Error("the sheets could not be drawn");
}
