// The CC0 sound set for Household (kits/household-sounds.md), as a sound bundle recipe (asset-tooling's docs/sound-bundles.md): a quiet home with
// a kitchen, running water and people who murmur. Voice limits, cooldowns, jitter and attenuation are those of
// the generated tones it replaces (Household's crates/household-client/src/audio.rs).
import path from "node:path";
import { runGameKit } from "asset-tooling/game-kit.ts";
import { FILES, gameSounds, jingle, loops, metalWood, own, rpgSfx, world } from "asset-tooling/sound-library.ts";
import { buildSoundBundle } from "asset-tooling/sound-bundle-build.ts";
import { kenneyImpact as impact, kenneyInterface as ui, kenneyRpg as rpg, oneShot as one, SOUND_RULES } from "asset-tooling/sound-bundle.ts";

export const HOUSEHOLD_SOUNDS = gameSounds({
  release: "household-sounds",
  recipeSource: "kits/household-sounds.ts", recipeRoot: path.join(import.meta.dirname, ".."),
  rules: SOUND_RULES,
  attenuation: { minDistance: 8, maxDistance: 60 },
  cues: [
    {
      kind: "ui.click", event: "a button was pressed", sound: "small click", ...own,
      maxVoices: 2, cooldownMs: 40, gainDb: -10, durationMs: [10, 100],
      clips: [one("ui.click.1", ui("click_001"))],
    },
    {
      kind: "ui.order", event: "somebody was sent somewhere", sound: "soft tap", ...own,
      maxVoices: 2, cooldownMs: 60, gainDb: -9, durationMs: [30, 200],
      clips: [one("ui.order.1", ui("drop_003"))],
    },
    {
      kind: "ui.refused", event: "that can't be done", sound: "short low denial", ...own,
      maxVoices: 1, cooldownMs: 150, gainDb: -5, durationMs: [40, 200],
      clips: [one("ui.refused.1", ui("error_008"))],
    },
    {
      kind: "home.money", event: "money came in or went out", sound: "coins in a hand", ...own,
      maxVoices: 1, cooldownMs: 300, gainDb: -2, durationMs: [100, 500],
      clips: [one("home.money.1", rpg("handleCoins2")), one("home.money.2", rpgSfx("item_coins_01"))],
    },
    {
      kind: "home.built", event: "a wall or a piece of furniture was put down", sound: "wooden knock", ...own,
      maxVoices: 2, cooldownMs: 60, pitchJitter: 0.2, gainDb: 0, durationMs: [50, 320],
      clips: [one("home.built.1", metalWood("wood_hit_01")), one("home.built.2", metalWood("wood_hit_04")), one("home.built.3", metalWood("wood_hit_06"))],
    },
    {
      kind: "kitchen.chop", event: "somebody chops food (retriggered)", sound: "knife on a board", ...world,
      maxVoices: 2, cooldownMs: 120, pitchJitter: 0.2, gainDb: -9, durationMs: [30, 200],
      clips: [
        { id: "kitchen.chop.1", layers: [{ source: impact("impactWood_light_000"), rate: 1.2, gain: [2, 3] }, { source: rpg("knifeSlice"), regionMs: [180, 300], rate: 1.4, gain: [1, 6] }] },
        { id: "kitchen.chop.2", layers: [{ source: impact("impactWood_light_002"), rate: 1.2, gain: [2, 3] }, { source: rpg("knifeSlice2"), regionMs: [200, 320], rate: 1.4, gain: [1, 6] }] },
      ],
    },
    {
      // Retriggered every 620 ms: the edges cross over.
      kind: "home.water", event: "somebody washes, waters or showers (retriggered)", sound: "running water", ...world,
      maxVoices: 2, cooldownMs: 500, pitchJitter: 0.1, gainDb: -19, durationMs: [650, 900], fades: { fadeInMs: 200, fadeOutMs: 260, cutFadeOutMs: 260 },
      clips: [[20, 900], [960, 1840]].map(([start, end], index) => ({ id: `home.water.${index + 1}`, layers: [{ source: loops("water_flowing"), regionMs: [start!, end!] as const }] })),
    },
    {
      // Retriggered every 600 ms.
      kind: "kitchen.sizzle", event: "somebody stirs a pan (retriggered)", sound: "food sizzling in a pan", ...world,
      maxVoices: 2, cooldownMs: 480, pitchJitter: 0.1, gainDb: -14, durationMs: [650, 900], fades: { fadeInMs: 200, fadeOutMs: 280, cutFadeOutMs: 280 },
      clips: [[4200, 5100], [4800, 5700], [6300, 7200]].map(([start, end], index) => ({ id: `kitchen.sizzle.${index + 1}`, layers: [{ source: FILES.panFrying, regionMs: [start!, end!] as const }] })),
    },
    {
      kind: "talk.murmur", event: "somebody talks (retriggered)", sound: "a mumbled syllable", ...world,
      maxVoices: 2, cooldownMs: 170, pitchJitter: 0.35, gainDb: -11, durationMs: [60, 280], variants: "random",
      clips: [
        one("talk.murmur.1", FILES.mumbleHuh), one("talk.murmur.2", FILES.mumbleHeh), one("talk.murmur.3", FILES.mumbleHah),
        one("talk.murmur.4", FILES.mumbleHaeh), one("talk.murmur.5", FILES.mumbleHuuh),
      ],
    },
    {
      kind: "talk.well", event: "a talk went well", sound: "two plucked notes going up", ...own,
      maxVoices: 1, cooldownMs: 900, gainDb: -18, durationMs: [200, 1000],
      clips: [one("talk.well.1", jingle("PIZZA08"))],
    },
    {
      kind: "talk.badly", event: "a talk went badly", sound: "two plucked notes going down", ...own,
      maxVoices: 1, cooldownMs: 900, gainDb: -15, durationMs: [200, 1000],
      clips: [one("talk.badly.1", jingle("PIZZA09"))],
    },
  ],
});

if (import.meta.main) await runGameKit({ repository: path.join(import.meta.dirname, ".."), name: HOUSEHOLD_SOUNDS.release, build: (options) => buildSoundBundle(HOUSEHOLD_SOUNDS, options) });
