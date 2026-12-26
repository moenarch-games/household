# Household

A life simulation for desktop and browser. (Working title.)

You look after the people of a household: where they live, what they do with their days, whom they
get on with. They have needs and a will of their own, and get on with life when you leave them to it.
You build and furnish their home yourself.

Three things are meant to set it apart, in the owner's words: you "can do more cool things", you can
"import your own stuff", and you can "link up with other people, like having sessions and servers".

**[Play it in the browser](https://moenarch-games.github.io/household/)**

![A home by day](docs/pictures/day.jpg)

## Status

Two milestones so far: *A day at home* (one home and its three people through days and nights) and
*Lives that go somewhere* (what the days add up to over weeks).

- **They live by themselves.** Ines, Teo and Marlo cook, eat, sleep, wash, read, watch, talk, quarrel
  and go to work, by their needs, their traits and how they get on. What they do, why, what comes next
  and what troubles them is always on screen.
- **You take a hand.** Select somebody, click a thing, a person or the floor, and choose. It goes
  into their queue, where you can move it forward or take it back.
- **Everybody wants something**: to cook really well, to be head of the archive, a fine room of their
  own, a wall of their own pictures, good dinners with everybody, or to be close to somebody. It takes
  weeks, and the wishes of three people under one roof get in each other's way. Whoever gets nowhere
  loses heart; whoever gets there has it for good, and wants something else.
- **Work has a course.** Four lines of work ask for different skills. Who comes on time, rested, in
  good spirits and able gets on, earns more and is asked for more. You choose the line, and short,
  full or long days: money against time for everything else.
- **Skills grow and fade.** Cooking, painting and learning change what comes out: better dinners,
  dearer pictures, a step up. Two hours a day teach, more does little, and what is left lying is
  forgotten. Whoever knows more can show the others, if they like them enough.
- **People remember.** A good dinner, dishes left standing, being woken at night: the slip says what
  somebody holds for or against whom. It decides who does whom a favour, and for whom is cooked.
- **Money can run out.** Bills come on Sundays and grow with what stands in the house. What is owed
  too long is paid with the furniture. The household's book has it all, and what comes to the table.
- **What they paint can hang in the home**, signed, as good as whoever painted it, and with your own
  pictures as its motif.
- **You build.** Walls, doors, windows, floors, paint, and about two dozen pieces of furniture, paid
  from the household's money. Time stands still meanwhile, and the game says what cannot be reached.
- **The sun moves** and shines in through the windows; in the evening the lamps come on where
  somebody is up.
- **Your own pictures** hang on the wall or lie on the floor as a rug.
- **The home is kept** between visits, and can be written to a file and opened as a neighbour's home
  in another game, natively or in the browser.

There are no servers, no more than one storey and no furniture of your own yet.

| | |
| --- | --- |
| ![In the evening](docs/pictures/evening.jpg) In the evening | ![What Ines needs and what comes next](docs/pictures/queue.jpg) What somebody needs, and what they have been told |
| ![Teo's life and work](docs/pictures/life.jpg) What Teo wants, how work goes, and what could change | ![The studio](docs/pictures/studio.jpg) A picture Marlo painted hangs over the bed |
| ![Drawing a wall](docs/pictures/build.jpg) Drawing a wall | ![A picture of one's own](docs/pictures/picture.jpg) A picture of one's own |

## How to play

| | |
| --- | --- |
| Left click | select somebody; with somebody selected, choose what they do there |
| Right drag, or `W` `A` `S` `D` | move the picture |
| Middle drag, wheel | turn it, come closer |
| `Space`, `1` `2` `3` | stop the time, or how fast it passes |
| `Tab` | the next person |
| *Their life* on a slip | their wish, work, skills, and who gets on with whom and why |
| the money at the top | the household's book: wages, bills, debts, what is eaten |
| `B` | build and furnish; `R` turns a piece, a right click puts it away |
| `V` | walls cut away, up or down |

On a touch screen: tap, drag, pinch and twist. *Help* in the game lists the same.

## Run it

```sh
scripts/fetch-kit.sh                        # the models; without them the game shows plain shapes
cargo run --release -p household-client
```

On Linux it needs ALSA's headers (`libasound2-dev`). For the page:

```sh
scripts/build-web.sh
python3 -m http.server -d web/dist
```

It draws with WebGPU where the browser has it and with WebGL 2 elsewhere.

To see how homes do when nobody interferes, for a week each, and how far a home that is played in
different ways has drifted apart after four:

```sh
cargo run --release -p household-sim --example days
cargo run --release -p household-sim --example played
```

## More

- [Decision Atlas](docs/decisions/atlas.md): what the owner decided and which questions are open
- [What a server needs](docs/server.md)
- [What a thing made by a player must contain](docs/player-made-things.md)
- [AGENTS.md](AGENTS.md): how the code is laid out and checked

## What the owner decided

2026-12-25: "my next game idea is a better version of the Sims, where you can do more cool things and
import your own stuff and link up with other people, like having sessions and servers. You should again
make use of my techstack".

This is a game of its own in that genre: its own people, homes, look and words. Everything beyond the
sentence above (the name included) is a proposal that is still open.
