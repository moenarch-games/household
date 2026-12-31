// Household's sounds (kits/household-sounds.md): that each recording is pinned, and a real build with FFmpeg.
import test from "node:test";
import { HOUSEHOLD_SOUNDS } from "../household-sounds.ts";
import { assertBundleBuild, assertRecipeCatalog, buildSkipReason } from "../../../asset-tooling/test/sound-bundle-checks.ts";

test("each cue has its own name, and each recording is pinned", () => assertRecipeCatalog(HOUSEHOLD_SOUNDS));

test("the build packs a verified, repeatable bundle", { skip: await buildSkipReason(HOUSEHOLD_SOUNDS), timeout: 300_000 }, async () => {
  await assertBundleBuild(HOUSEHOLD_SOUNDS);
});
