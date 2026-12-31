# The models

A house, what stands in it, its garden and the people who live there. Only this game uses them, so all of it is here: the recipes, what they start from, and the finished models in `assets/household-kit`.

| | |
| --- | --- |
| `recipes/household_kit.py` | house, furniture, garden, pastimes and what grows: original procedural work |
| `recipes/household_people.py` | a woman, a man and a child with clothes, hair and movements, made from the bodies |
| `bodies/` | [Quaternius' Universal Base Characters](https://quaternius.com/packs/universalbasecharacters.html), CC0, as downloaded |
| `../assets/household-kit.shapes.json` | which cells a piece takes and how it is used; the game's rules read it, and the pieces are modelled to it |

The look (soft shapes, warm limewash, clay, sage, teal and mustard, brass and oak) is a proposal for a game whose look is still open. Nothing is modelled after another game's objects.

## Build

```sh
ASSET_TOOLING_BLENDER=<blender> bun kit/build.ts            # writes assets/household-kit
ASSET_TOOLING_BLENDER=<blender> bun kit/build.ts --review   # and pictures of everything in target/kit/review
```

[asset-tooling](https://github.com/moritzbrantner/asset-tooling) is the tool, not the home of the models: a checkout beside this repository, or at `$ASSET_TOOLING`, runs Blender and writes the bundle. It needs KTX-Software's `ktx` as well.

The build stops when a piece is missing, has too many triangles, leaves the floor its shape takes, or the kit weighs more than 14 MB. Commit the recipes and `assets/household-kit` together. Files there are named by their contents, so a changed piece adds only itself to the repository; do not commit pictures of the models.

## Pieces

Keys are `household-kit.kit.<piece>`. Metres, +Y up, right-handed; a piece's face looks along +Z.

| Pieces | Use |
| --- | --- |
| `wall.side`, `.door`, `.door.front`, `.window`, `.window.tall`, and `.low` | one face of a metre of wall, whole or cut down towards the camera; near white, for the player's paint |
| `wall.cap`, `wall.post` | close a wall's top and its corners |
| `door`, `door.front`, each with `.leaf`; `window`, `window.tall` | frames with their leaf at its hinge |
| `floor.*` | a metre of floor, tinted by the game |
| furniture | named as in the shapes file |
| `<furniture>.idle`, `.used`, `.sown`, `.young`, `.ripe` | shown on the piece of that name only now and then: while nobody has it, while somebody is at it, as something grows |
| `prop.*` | held at the joint `hold` or put down |
| `garden.*` | lawn (4 m), tufts and flowers, hedge, fence, tree, street, street lamp |
| `person.woman.*`, `person.man.*`, `person.child.*` | skin, face, hair, tops, trousers, shoes; `.clips` holds the movements |

**Colours** are per vertex, with occlusion baked in; two small tiling textures give wood its grain and cloth its weave. The game multiplies floors, walls, clothes, hair and skin, which are near white, by the player's colour. The material `picture` takes a player's own picture, `glow` and `screen` shine while the lamp or the screen is on.

**People:** every piece of a figure is skinned to one skeleton, and its movements are made to the furniture: hands at a worktop 0.92 m high, keys at 0.74 m, a seat 0.45 m high, a bed or a bath at height 0. The game raises the body by the difference. The child is 1.27 m tall, reaches up to the same furniture, and on a chair its feet hang. The clothes are everyday ones, and the pieces under them are plain skin without detail; the game never shows a person without a top, trousers and shoes.
