// Builds the models of this game (kits/household-kit.md) from the Blender recipes in kits/recipes:
//
//   ASSET_TOOLING_BLENDER=<blender> bun kits/household-kit.ts [--textures half]
//
// The recipes, the bodies and the finished models live here. asset-tooling is only the tool: the checkout that
// kits/tsconfig.json names runs Blender and writes the bundle. It also needs `ktx`. The build is left in
// target/kits/household-kit, and the finished models are written to assets/kits/household-kit.
import path from "node:path";
import { mkdir, readFile, rm } from "node:fs/promises";
import { Logger, NodeIO, prune, type Document } from "asset-tooling/gltf.ts";
import { GLTF_RESOURCES_BUNDLE_PROFILE } from "asset-tooling/asset-bundle.ts";
import { storeAssetObject } from "asset-tooling/asset-store.ts";
import { blenderScriptSpec } from "asset-tooling/blender-script-spec.ts";
import { readKitRecipe, runGameKit } from "asset-tooling/game-kit.ts";
import { sha256Bytes } from "asset-tooling/hash.ts";
import { buildKitPart, documentBounds, exportKitBundle, ktx2Assets, triangles } from "asset-tooling/kit-bundle.ts";
import type { AssetRef } from "asset-tooling/operations.ts";

/** The kit's name: its folder in assets/kits, and the start of every key. */
const KIT = "household-kit";
const REPOSITORY = path.join(import.meta.dirname, "..");
const RECIPES = path.join(import.meta.dirname, "recipes");
const BODIES = path.join(import.meta.dirname, "sources/bodies");
const SHAPES = "assets/household-kit.shapes.json";
const FIGURES = { woman: "Superhero_Female_FullBody", man: "Superhero_Male_FullBody", child: "Superhero_Male_FullBody" };
/** The most triangles of a piece, by the start of its name; the longest start counts. A room is seen from 6 to 20 m. */
const TRIANGLES: Record<string, number> = {
  "": 3000, wall: 20, floor: 600, bed: 8000, sofa: 6000, armchair: 4500, bookshelf: 7500, shower: 8000, "garden.tree": 9000, "garden.hedge": 3500, prop: 900,
  piano: 4500, desk: 3800, "game-table": 3500, "stove.tiled": 5500, "vegetable-bed": 7000, "apple-tree": 5000,
  person: 3000, "person.woman.skin": 4800, "person.man.skin": 4800, "person.child.skin": 4800,
};
/** What the kit may cost: materials, megabytes of textures on the graphics card and of download. */
const BUDGET = { materials: 15, textureMemoryMB: 1, downloadMB: 14 };

type Files = Record<string, Uint8Array>;
type Shape = { stands: string; footprint: [number, number]; height: number };

/** The run's document with only the piece's node left, with its joints, and movements only where they belong. */
async function onlyPiece(io: NodeIO, bytes: Uint8Array, piece: string): Promise<Document> {
  const document = (await io.readBinary(bytes)).setLogger(new Logger(Logger.Verbosity.WARN));
  let found = 0;
  for (const node of document.getRoot().listNodes()) {
    if (!node.getMesh()) continue;
    if (node.getName() !== piece) node.dispose();
    else {
      found += 1;
      // A skinned mesh goes where its joints are: at the root nobody takes it for moved by its parents.
      if (node.getSkin()) document.getRoot().listScenes()[0]!.addChild(node);
    }
  }
  if (found !== 1) throw new Error(`the recipe wrote ${found} nodes named '${piece}'`);
  if (!piece.endsWith(".clips")) {
    for (const animation of document.getRoot().listAnimations()) {
      for (const part of [...animation.listChannels(), ...animation.listSamplers()]) part.dispose();
      animation.dispose();
    }
  }
  await document.transform(prune({ keepAttributes: true, keepSolidTextures: true, keepLeaves: true }));
  return document;
}

/** What is bumped into is what is seen: a piece stays inside its half-metre cells, but for a fringe or a leaf. */
function fits(name: string, document: Document, shape: Shape | undefined) {
  const most = TRIANGLES[Object.keys(TRIANGLES).filter((start) => name.startsWith(start)).sort((a, b) => b.length - a.length)[0]!]!;
  if (triangles(document) > most) throw new Error(`${name} has ${triangles(document)} triangles, more than its ${most}`);
  if (!shape || !["floor", "rug"].includes(shape.stands)) return;
  const { min, max } = documentBounds(document);
  for (const [axis, cells] of [[0, shape.footprint[0]], [2, shape.footprint[1]]] as const) {
    if (max[axis] > cells / 4 + 0.1 || min[axis] < -cells / 4 - 0.1) throw new Error(`${name} does not keep to its floor along ${"xyz"[axis]}`);
  }
  if (min[1] < -0.011 || max[1] > shape.height + 0.35) throw new Error(`${name} is not as high as its shape says`);
}

async function buildHouseholdKit({ outDir, log }: { outDir: string; log: (line: string) => void }) {
  const work = path.resolve(outDir);
  await mkdir(work, { recursive: true });
  const shapesBytes = await readFile(path.join(REPOSITORY, SHAPES));
  const shapes = JSON.parse(shapesBytes.toString("utf8")) as { objects: Record<string, Shape> };
  // kit_common.py is the one of asset-tooling that kits share.
  const [things, people, common] = await Promise.all(["household_kit.py", "household_people.py", "kit_common.py"].map((name) => readKitRecipe(RECIPES, name)));
  const bodies = Object.fromEntries(await Promise.all([...new Set(Object.values(FIGURES))].flatMap((body) =>
    ["gltf", "bin"].map(async (extension) => [`${body}.${extension}`, await readFile(path.join(BODIES, `${body}.${extension}`))] as const))));

  /** One run of Blender, which writes every piece of its part as a node of one file. `inputs` names the files a recipe reads. */
  const run = (part: string, script: string, inputs: Record<string, string>, files: Files, parameters: object) => {
    log(part);
    const spec = Object.fromEntries(Object.entries({ script, ...inputs }).map(([name, file]) => [name, { path: file, sha256: sha256Bytes(files[file]!) }]));
    return buildKitPart(work, {
      workspace: path.join(work, "pieces", part), files, use: "source", allowedValidatorWarnings: part in FIGURES ? ["NODE_SKINNED_MESH_NON_ROOT"] : [],
      spec: blenderScriptSpec({
        assetId: `${KIT}.kit.${part}`, inputs: spec as { script: { path: string; sha256: string } }, blenderVersion: things!.blenderVersion,
        arguments: { schemaVersion: 1, ...parameters }, output: "household.glb", reproducibility: "approximate",
      }),
    });
  };
  const thing = { "household_kit.py": things!.bytes, "kit_common.py": common!.bytes };
  const runs = await Promise.all([
    ...["house", "pastimes"].map((part) => run(part, "household_kit.py", { common: "kit_common.py" }, thing, { part })),
    ...Object.entries(FIGURES).map(([figure, body]) => {
      const files = { ...thing, "household_people.py": people!.bytes, "body.gltf": bodies[`${body}.gltf`]!, "body.bin": bodies[`${body}.bin`]! };
      return run(figure, "household_people.py", { kit: "household_kit.py", common: "kit_common.py", body: "body.gltf", bodyData: "body.bin" }, files, { figure });
    }),
  ]);

  const io = new NodeIO(), names: string[] = [], assets: AssetRef[] = [];
  for (const { document: whole, observations } of runs) {
    const bytes = await io.writeBinary(whole);
    for (const { name } of observations.pieces as { name: string }[]) {
      const document = await onlyPiece(io, bytes, name);
      fits(name, document, shapes.objects[name]);
      names.push(name);
      assets.push((await storeAssetObject(work, { bytes: await io.writeBinary(document), kind: "scene", mediaType: "model/gltf-binary" })).asset);
    }
  }
  for (const name of Object.keys(shapes.objects)) if (!names.includes(name)) throw new Error(`no piece for the shape '${name}'`);

  log("textures and bundle");
  const delivered = await ktx2Assets(work, KIT, assets);
  await rm(path.join(work, "bundle"), { recursive: true, force: true });
  const packed = await exportKitBundle(work, {
    tarName: `${KIT}.kit.tar`, log,
    invocation: { parameters: { profile: GLTF_RESOURCES_BUNDLE_PROFILE, assets: names.map((name) => ({ key: `${KIT}.kit.${name}`, variant: "default" })) }, inputs: { assets: delivered, attachments: [] } },
  });
  log(`${names.length} pieces, ${(packed.tarByteLength / 1e6).toFixed(1)} MB`);
  return {
    ...packed,
    lineage: {
      recipes: { "kits/recipes/household_kit.py": things!.sha256, "kits/recipes/household_people.py": people!.sha256, "kit_common.py": common!.sha256 },
      sources: { [SHAPES]: sha256Bytes(shapesBytes), ...Object.fromEntries(Object.entries(bodies).map(([file, bytes]) => [`kits/sources/bodies/${file}`, sha256Bytes(bytes)])) },
      blenderVersion: things!.blenderVersion, release: KIT,
    },
  };
}

if (import.meta.main) await runGameKit({ repository: REPOSITORY, name: KIT, budget: BUDGET, build: buildHouseholdKit });
