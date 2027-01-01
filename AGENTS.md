# Household

A life simulation for desktop and browser. The README has how to play and the commands.

## Boundaries

- `household-sim` owns the game. It draws nothing, reads no input and no clock, and computes in whole numbers (millimetres; `clippy::float_arithmetic` is denied, but for the reader of a kit's metres in `catalogue`).
- `World` is the state of a game. `World::apply(player, command)` is the only way to change it from outside, `World::tick` the only way time passes. Rights are checked in `apply`, never in the client.
- `State` is what is saved, sent and hashed; `Plan` (rooms, ways) and events are derived and never are. Raise `save::VERSION` when `State` changes. A file of another version is refused and the player begins anew: no migration and no old files in the tests while the game is an experiment.
- `Catalogue::read` is the only way furniture gets in: a shape (`assets/household-kit.shapes.json`) and a use (`catalogue.json`), checked against `limits`. No other code names a particular piece. A person looks for a `Service`, not for a kind. `docs/player-made-things.md` has the format.
- `choose` picks what somebody does by themselves, `errand` splits a task into what is done where, `live` carries it out step by step and runs the needs down, `plan` answers what is a room and how to get anywhere, `survey` says what is wrong with a home, `watch` counts what people do over days.
- `grow` has what grows on a lot and the larder it goes into, `music` what people do with each other without talking: playing, listening, a game for two. Both read what a kind offers (`tends`, `heard`, `together`) and know no piece by name.
- What goes on between homes: `street` has visits, invitations, the door and what households owe each other, `evening` what having somebody over is likely to cost and bring and what it did, `pass` what is given, lent or sold, `furnish` what a household nobody plays buys. A household answers for its own people only; whether a player looks after it is asked in `World::is_played` and nowhere else. What a guest may do is decided in `World::can`.
- The neighbours of a new game are home files (`crates/household-sim/homes`), written by the `homes` example. Change them there, not by hand, and run it again when `save::VERSION` rises.
- `circle` has whom somebody belongs to: the circles that meet, the rules of a home, and what it is to have nobody. There is no score of its own for it: how somebody stands is what the others think of them (`Person::liking`), so whatever moves that counts. Work and skill are means; no wish is for them alone (D7.i12).
- `provide` has what somebody works for: whose wages are in the purse, whom a piece would do good, and who is glad to have earned it. Everything that leaves a purse goes through `World::spend`, and everything earned through `World::earn`. `room` has who has a room of their own, and whose wages wait in the walls until somebody gets one.
- `family` has kin, couples, weddings and children. Who may become a couple is decided in `World::could_pair` and nowhere else: grown-up, not related, and never somebody with whoever was grown up when they were a child. Keep it that strict, and its test with it. `relatives` has how long those who live apart have had no time for each other, and what it does to them.
- What builds up over weeks: `person` holds needs, feelings and skills, `work` the lines of work and how a day there counts, `wish` what somebody wants, `purse` bills, debts and food. These rules are meant to pull against each other: after a change run the `played` example and see that no plan is best at everything.
- physics-engine is not used: a house is a grid that is judged at once and alike everywhere (the reason is in `plan.rs`).
- `household-client` draws `World` and turns input into commands; it decides no rule. `game` is the game as the player holds it, `hud` the panels, `words` what they say, `stage` what stands on the lot, `figure` the people, `light` the hour, `picture` the player's pictures, `files` and `store` homes as files and between visits, `guide` the tutorial, `app` the window, `offscreen` pictures without one.
- The game's models live here (Decision D4.i10; the older, separate `household-kit` stays as it is, D5.i11): recipes in `kits/` (`kits/household-kit.md` says how to build them), the finished ones in `assets/kits/household-kit`, which `kits/household-kit.ts` writes and nobody edits by hand. asset-tooling is only the tool that builds them, a checkout beside this repository; commit no model, recipe or picture of this game there. What several games share belongs in a kit of its own under moenarch-games. `release` reads the models by their names, in the browser as one archive that `scripts/pack-kits.sh` packs; for a missing one plain shapes stand in.
- The browser draws with WebGPU, or mirrors the render world into render-engine's WebGL 2 lane (`gpu/webgl.rs`, `web/webgl.js`). Where WebGPU fails or is lost, the page starts again on WebGL 2 (`web::show_error`). `scripts/fetch-webgl.sh` pins that lane to the revision of render-engine in `Cargo.toml`; raise both together.
- Reusable rendering, audio, input and settings belong in their own repositories, pinned by commit in `Cargo.toml`. Report what they lack there; keep a workaround here small and name its issue.
- Assume neither one player nor one lot nor one screen: `docs/server.md` says what a server will need.
- What a new mechanic adds to the screen is unknown to a new player: give it a `Lesson` in `guide` or put it behind one that is there, and keep its button away until then (D17.i22).
- `docs/decisions/atlas.md` separates the owner's decisions from open questions. Do not record your own choice as decided.

## Decency

Everyday adults. Washing and the toilet are discreet, nothing is sexual, nobody comes to harm for amusement. Take no name, word, marker, layout, character or design from another life simulation.

## Checks

Before a push, run here:

- `cargo fmt --all -- --check`
- `cargo clippy` and `cargo test --release --locked` for what changed: `-p household-sim` or `-p household-client`

CI (`Validate`) runs these on every pull request. Run one here only to reproduce a failure:

- `rust`: Clippy natively and for wasm32, all tests (the unattended weeks among them), the native build, and `scripts/cross-build-hashes.sh`: the same weeks on native and wasm32
- `page`: `scripts/build-web.sh`, then `node scripts/check-web.mjs OUT`: somebody is told to do something, a wall is built, furniture and a picture placed, the home kept and opened again, every panel opened and a neighbour's home looked at. It reaches WebGL 2 only. Its pictures are the run's artifact `web-check`; look at them after a change to the page

Tools for looking at a result:

- `cargo run --release -p household-sim --example days` after a change to needs, choices or furniture: a week in a dozen homes, with how people spent it and what they gave up
- `cargo run --release -p household-sim --example played` after a change to work, wishes, skills or money: the first home left alone and played by several scripted plans, after one week and after four
- `cargo run --release -p household-sim --example street` after a change to what goes on between homes: every home of the street lived in by several scripted plans (hosts, visits, trades, works, learns, and one that mixes them), and how each plan ranks at money, mood, wishes, neighbours and skills. No plan should be first or last everywhere. Its first two numbers are weeks and streets, `--from SEED` says where the seeds begin, `--home N` and `--only PLAN,…` play less, `--strangers` puts three homes made from the seed next to the first, `--counts` adds what they did, `--each` how every week went. Judge on seeds you did not tune on; run many streets on a GitHub runner
- `cargo run --release -p household-client -- --screenshot FILE --at DAY:HOUR:MINUTE` after a change to what is drawn, and look at the picture. `WGPU_FORCE_FALLBACK_ADAPTER=1` draws on the CPU, `HOUSEHOLD_KIT` names another build of the kit. `offscreen.rs` lists the other options
