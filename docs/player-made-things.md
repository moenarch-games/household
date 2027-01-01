# What a thing made by a player must contain

Players cannot bring furniture of their own yet; they can bring pictures. But the game's own
furniture already comes in through the one door such a thing would use, and this page says what has to
pass it. What people may bring, how large and how offensive content is dealt with are open questions
(see `decisions/atlas.md`).

## A piece of furniture is data

Nothing in the code names a particular piece. A kind has three parts:

| Part | Where the game's own is | Read by |
| --- | --- | --- |
| **Shape**: the floor it takes, its height, how it stands, where a person uses it, where small things stand on it, where its lamp is | the kit's descriptor, `assets/household-kit.shapes.json`, `household-shapes-v1` | `Catalogue::read` |
| **Use**: name, price, group, and what it offers to whom | `crates/household-sim/catalogue.json`, `household-catalogue-v1` | `Catalogue::read` |
| **Model**: meshes and materials | the kit's archive, `household-kit.kit.<model>` | `household-client`, `release.rs` |

The simulation needs the first two and never sees the third. Without a model the client draws a plain
block of the shape's size, so a thing whose model is missing or refused can still be used.

### Shape

- Lengths are metres, seen from the middle of the footprint; `x` to the right, `z` to the front.
- `footprint`: half-metre cells, at most 8 by 8. `height`: at most 2.6 m.
- `stands`: `floor`, `wall`, `flat` (one walks over it), `door`, `window`.
- `places`, at most 8, each with an `id`: `at` (where the body is), `looks` (quarter turns),
  `posture` (`stand`, `sit`, `lie`), `height` of the seat, and `from`: the spots one gets there from,
  just outside the footprint.
- `slots`, at most 12: `[x, height, z]` where a plate or pot can stand.
- `lamp`: `at`, `lumens` (up to 3000) and `tint`.

### Use

- `key`, `name` (40 characters), `blurb` (160), `group`, `price` (up to 20,000), `charm`, and `model`
  if the model has another name.
- `offers`, at most 8. Each says what one does there: `verb` (what the player picks; without it only
  the game uses it as part of something larger, such as chopping), `doing` (the words on the card),
  `movement`, `minutes` from and to, `until` a need is met, `gives` (percent of a need in an hour, up
  to 900 either way), `quality`, `places`, and `private`, `noise`, `asleep`, `skill`, `prop`, `earns`. `skill` is what doing it
  teaches; `earns` is what comes of it, from a beginner and from a master, and `makes` names the kind it
  becomes when it stays at home instead of being sold.
- `made`: people make this kind themselves and nobody can buy it. It hangs on a wall or stands on the
  floor, where there is room for it.
- `together`, in an offer: what it gives besides while somebody else does the same there. `heard`: who
  is in the room hears it, likes it by the player's `skill`, and may sit down to listen; two who are
  heard in one room are together too.
- `grows`: `days` until it can be picked, `portions` in a harvest (at most 60 and 40), and whether it
  `lasts` or is sown each time. Offers that see to it say what they do in `tends`: `sow`, `water` or
  `harvest`, and can be taken up only when that is of use. It grows by day, outside, while it is wet.
- `service` says what it counts as when somebody plans: `cold-store`, `worktop`, `hob` and so on. A
  person who cooks looks for a `hob`, not for the game's stove, so another maker's stove works at once.
- Movements, needs, skills and props are the game's own lists. A thing cannot bring a new one yet.

### Model

- A glTF binary with one scene, in metres, standing at height 0 with its front to `+z`.
- Materials named `picture` show the player's picture, `glow` and `screen` shine while the lamp or
  the screen is on.
- Models named after a piece's and one of these are shown on it for a while: `.idle` while nobody has
  taken it, `.used` while somebody is at it, `.sown`, `.young` and `.ripe` as something grows.
- The game's own pieces keep to the triangle counts and textures in `kits/household-kit.ts`. For a stranger's piece the limits are still to be chosen.

## Where it is checked

- `Catalogue::read` (`crates/household-sim/src/catalogue.rs`) checks both texts before a world sees
  them: size of the text, unknown fields, every number against `limits`, that offers name places that
  exist, that a kind has a shape. It returns the first thing that is wrong and takes nothing in.
  `tests/home.rs` feeds it broken ones.
- `survey.rs` tells the player when a piece stands where nobody can use it.
- `render-engine-kits` reads the models and refuses files it cannot.

## Pictures

A player's picture is the first thing that comes from outside.

- The client reads PNG or JPEG, turns it the way it was held, crops it to 4:3, scales it to 512 by 384
  and writes a new JPEG of at most 256 KB. The original leaves nothing behind, its metadata included.
- The world knows only a `PictureMeta`: a name, a size and an id, which is the first half of the
  SHA-256 of the bytes. The bytes are kept beside the world, in an `Album`.
- `PictureMeta::check_bytes` checks bytes that come from a file: JPEG, size, and that they have the id
  they claim. A household can have 12.

## Things made in the game

A painting is a piece of furniture like any other, with who made it and how good it is (`Object.made`)
beside its kind. It moves with the home's file; its maker's name stays when the maker does not come
along. If the household has pictures of the player's, one of them is its motif. The stools and shelves
of the workbench use the same field, and one sits as well on a stool as it was made.

## What is missing before players can bring furniture

1. A package that holds shape, use and model as one file, named by its contents as pictures are.
2. A key that cannot collide with the game's or another player's, such as `<contents>/<name>`.
3. Limits for a model: triangles, texture size, bytes, and a check that it fits its footprint.
4. A catalogue for each world (`World::of` takes one already), saved with the home or fetched by id.
5. A rule for prices and strengths, or anybody's bed cures tiredness in a minute.
6. Decisions on who sees a stranger's thing and how it is reported and removed.
