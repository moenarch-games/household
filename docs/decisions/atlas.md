# Decision Atlas

The canonical map of product intent for Household. **Decisions** are the owner's. **Questions** are
open: each says what is implemented meanwhile, which is an interim choice and not a decision.
Answered entries are never rewritten; a later Decision links to and supersedes them. New entries take
an issue-derived ID (`D2.i12`, `Q3.i12`) so parallel pull requests never collide.

What works today is described in the [README](../../README.md).

## Decisions

- **D1** (owner, 2026-12-25): "my next game idea is a better version of the Sims, where you can do
  more cool things and import your own stuff and link up with other people, like having sessions and
  servers. You should again make use of my techstack"

That sentence is all the owner has said about this game. What follows from it is written as questions.

### Applied from elsewhere

Not decisions about Household: readings and rules by whoever ordered the first milestone, open to
correction.

- **A1** (2026-12-25): it is a game of its own in the genre. No name, word, character, marker,
  invented speech, screen layout, object design or art style is taken from another life simulation.
- **A2** (2026-12-25): what the player sees is modelled in Blender, in a kit of
  moritzbrantner/asset-tooling that this game pins, as in the owner's other games (see Q12).
- **A3** (2026-12-25): everyday adults; washing and the toilet are discreet; nothing sexual; nobody
  comes to harm for amusement.

## Questions

- **Q1** What is the game called? *Interim:* Household, a working title. *Recommendation:* keep it
  until a name turns up that says what is special about it, then rename before the first server.
- **Q2** Which "more cool things" come first? *Interim:* none; the first milestone is a full ordinary
  day. *Recommendation:* things people make together that stay in the world: a band that rehearses in
  the garage and plays for the street, a workshop whose products furnish the home, a garden that feeds
  a table of guests. They use what is there (skills, furniture as data, several people at one thing)
  and are more fun with others watching, which is what servers are for.
- **Q3** What may players import, and in what form? *Interim:* pictures (JPEG or PNG), for a wall or a
  rug, cropped to 4:3 and made small, twelve a household; and whole homes as one file. Furniture is
  data already, but only the game's own catalogue is read. *Recommendation:* furniture next, as one
  glTF file with a small description of its use ([what it must contain](../player-made-things.md)),
  tried out in the build mode before it can be placed.
- **Q4** How large may imported things be, and what happens to broken or offensive ones? *Interim:*
  hard limits where a file is read, and a plain refusal; nothing leaves the player's own computer, so
  nothing is moderated. *Recommendation:* the same limits on a server; others see an imported thing
  only after the server's host has allowed it, with a plain stand-in until then and a way to report
  and hide it.
- **Q5** How do players share a world? *Interim:* they do not yet. The simulation is ready for it:
  several homes side by side, commands that name their player, rights checked inside
  ([what a server needs](../server.md)). *Recommendation:* a small street that a server keeps, one
  household for each player, everybody's homes visible and open to visits; later sessions among
  friends without a server through game-server's home hosting.
- **Q6** What may one do in somebody else's home? *Interim:* look at it. Only its own players may
  direct a household's people or build. *Recommendation:* visitors may use and talk but not take,
  break or build; the hosts can give more to single players, and can always send somebody home.
- **Q7** Does the player direct a household from above, or are they one person in it? *Interim:* from
  above, any of the household's people. *Recommendation:* keep this alone; on a server let each
  player also choose one person as theirs, whom only they direct.
- **Q8** Which needs and traits do people have? *Interim:* food, sleep, washing, toilet, fun, company
  and ease; eleven traits, two or three each, which change how fast a need falls and what somebody
  likes to do. *Recommendation:* keep the seven needs, and add depth through traits, skills and
  memories rather than more bars.
- **Q9** How free are people? *Interim:* they decide for themselves whenever nobody has told them
  anything, and drop what they were told only when a need becomes dire. It cannot be turned down.
  *Recommendation:* a choice a household makes among three: as now; only needs, no pastimes; and only
  what they are told, except to save themselves.
- **Q10** How do work and money go? *Interim:* a job has weekdays, hours and a wage; whoever works
  leaves the lot and comes back. Food, bills and furniture cost money. A painting sells for a little.
  *Recommendation:* leave it that simple until Q2 is answered; money earned by what people make would
  say more about them than a career ladder.
- **Q11** How does time pass with several players? *Interim:* the world has one clock. Each player
  asks for a speed and the slowest wish counts, so anybody can pause. *Recommendation:* on a server
  one steady speed, faster only while everybody who is there wants it, and no pause; building then
  happens while life goes on around it.
- **Q12** Where do the models live? *Interim:* in moritzbrantner/asset-tooling as `household-kit`,
  pinned by the game. This was the requester's reading of how the owner's other games work, not the
  owner's word. *Recommendation:* keep it.
- **Q13** How does it look, and where is it set? *Interim:* a painted wooden model house: soft edges,
  plain warm colours, no wear, walls cut open towards the camera; an ordinary street of today.
  *Recommendation:* keep it. It reads well from above, is cheap to draw in a browser and leaves room
  for imported things of any style.
- **Q14** Do children, ageing, death and romance come? *Interim:* none of them. Nothing excludes them:
  a body is a name in the kit, a relation is a number to grow on, and people come and go from a
  household. *Recommendation:* moving in and out and friendship across households first, because
  servers need them; then partners and children; ageing only as a choice.
- **Q15** How large do homes get? *Interim:* a lot of 16 by 13 m on one floor, eight people a
  household. Every place already says which level it is on. *Recommendation:* a second floor and
  stairs in the milestone after the server.
