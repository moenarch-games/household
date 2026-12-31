# Household's sounds

A kitchen, running water and people who murmur.

`kits/household-sounds.ts` builds them as a [sound bundle](https://github.com/moritzbrantner/asset-tooling/blob/main/docs/sound-bundles.md) from recordings that are all CC0, into `assets/kits/household-sounds`:

```sh
bun kits/household-sounds.ts   # needs FFmpeg and an asset-tooling checkout beside this repository, with `bun install` and `git lfs pull` done there
bun test kits/test/household-sounds.test.ts
```

- **In the game.** The entry `household-sounds.sound-manifest` is what game-audio's `SoundManifest::from_json` reads; the addresses of its clips count from the kit's folder. The game still plays its generated tones: the kit has their voice limits, cooldowns, jitter and attenuation, so that its manifest can take their place. A cue's name needs a dot, so some differ from the game's.
- **Mix.** The gains put each cue's loudest 100 ms about 3 dB under the tone it is for, or at 0 dB where a clip is too quiet for that. They were set by measurement. **Nobody has listened to them in the game yet.**
- **Sources.** Packs and single files from OpenGameArt, previews from Freesound, and Kenney's packs. asset-tooling's `src/sound-library.ts` has their addresses and authors, and the kit's descriptor names them for every clip.

## Clips

| Clip | ms | Gain | Sounds like | Source |
| --- | --- | --- | --- | --- |
| `ui.click.1` | 47 | -10 | small click | Interface Sounds — click_001 |
| `ui.order.1` | 176 | -9 | soft tap | Interface Sounds — drop_003 |
| `ui.refused.1` | 139 | -5 | short low denial | Interface Sounds — error_008 |
| `home.money.1` | 308 | -2 | coins in a hand | RPG Audio — handleCoins2 |
| `home.money.2` | 341 | -2 | coins in a hand | 80 CC0 RPG SFX — item_coins_01 |
| `home.built.1` | 204 | 0 | wooden knock | 100 CC0 metal and wood SFX — wood_hit_01 |
| `home.built.2` | 266 | 0 | wooden knock | 100 CC0 metal and wood SFX — wood_hit_04 |
| `home.built.3` | 186 | 0 | wooden knock | 100 CC0 metal and wood SFX — wood_hit_06 |
| `kitchen.chop.1` | 101 | -9 | knife on a board | Impact Sounds — impactWood_light_000 (at 1.2×) + RPG Audio — knifeSlice, 0.18–0.3 s (at 1.4×) |
| `kitchen.chop.2` | 106 | -9 | knife on a board | Impact Sounds — impactWood_light_002 (at 1.2×) + RPG Audio — knifeSlice2, 0.2–0.32 s (at 1.4×) |
| `home.water.1` | 880 | -19 | running water | 30 CC0 SFX loops — water_flowing, 0.02–0.9 s |
| `home.water.2` | 880 | -19 | running water | 30 CC0 SFX loops — water_flowing, 0.96–1.84 s |
| `kitchen.sizzle.1` | 900 | -14 | food sizzling in a pan | Egg frying in pan, 4.2–5.1 s |
| `kitchen.sizzle.2` | 900 | -14 | food sizzling in a pan | Egg frying in pan, 4.8–5.7 s |
| `kitchen.sizzle.3` | 900 | -14 | food sizzling in a pan | Egg frying in pan, 6.3–7.2 s |
| `talk.murmur.1` | 243 | -11 | a mumbled syllable | dialogue_mumble_huh |
| `talk.murmur.2` | 247 | -11 | a mumbled syllable | dialogue_mumble_heh |
| `talk.murmur.3` | 204 | -11 | a mumbled syllable | dialogue_mumble_hah |
| `talk.murmur.4` | 216 | -11 | a mumbled syllable | dialogue_mumble_haeh |
| `talk.murmur.5` | 198 | -11 | a mumbled syllable | dialogue_mumble_huuh |
| `talk.well.1` | 562 | -18 | two plucked notes going up | 85 Short music jingles — jingles_PIZZA08 |
| `talk.badly.1` | 560 | -15 | two plucked notes going down | 85 Short music jingles — jingles_PIZZA09 |
