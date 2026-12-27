# What a server needs, and what is ready for it

Nothing here is networked yet. The simulation is written so that it can be. This page compares it with
[game-server](https://github.com/moritzbrantner/game-server) as of `b46cd43` (2026-12), read but not
yet used.

## What the simulation already does

| Need | Here |
| --- | --- |
| One authority | Only `World::apply(player, command)` and `World::tick()` change a world. A command that is refused changes nothing and says why (`Refusal`). |
| Who may do what | Rights are checked in the simulation, not in the client: a player directs and builds for their own household only. Tests try it as a stranger. Work, hours and what is eaten are commands like the others. |
| Several homes | A world holds any number of lots, households and players (a file at most 64 lots). Each lot has its own plan and is worked out by itself. |
| Homes that meet | A street of homes on one clock, whose people visit, ask each other over and hand things on (`street`, `pass`). What a guest may do is checked in `World::can`, who comes in in `World::door`. Nothing there asks whose player it is, but for one question: `World::is_played`. |
| Joining later | `World::save` and `load` take the whole state; a world that was read back goes on exactly as it would have (a test compares a day). |
| Agreement | Whole numbers only, a seeded chance that is part of the state, ordered maps. Native and wasm32 give the same hashes for a week in four homes and a street (`scripts/cross-build-hashes.sh`). |
| Time | A tick is a tenth of a second. Speed is a request: the world goes at the slowest speed any present player asked for, so one player's pause stops all. This is a stand-in for a decision. |
| Derived things | Rooms, ways and troubles (`Plan`) are worked out from the state and never sent or saved. |

## What game-server offers

- A `GameSimulation` trait: `tick_hz`, `max_players`, `add_player`, `remove_player`, `apply_command(player,
  sequence, payload)`, `advance_tick`, `snapshot`, `snapshot_for`, `restore_checkpoint`,
  `command_rejected`. `World` maps onto it nearly one to one.
- Sessions over WebTransport, and homes hosted by a player over WebRTC. Reconnecting within a grace
  period, stopping when nobody is there and starting again from a checkpoint: right for a home that
  sleeps while its people are away.
- Limits: a command 1,024 bytes, a snapshot 65,535 bytes, a control message 4 KiB, a checkpoint 8 MiB.

## What the next milestone has to do

1. **An adapter** (`household-server`): commands and state in postcard, a player's session tied to a
   `PlayerId`, `Refusal` as the answer to a refused command.
2. **Keep a snapshot small.** The first home after three days of use is about 3 KB in postcard and the
   street of four about 10 KB, so two dozen homes would fit into one snapshot of 65,535 bytes (a test
   holds one home under 20,000 and the street under 60,000). Commands are far below their limit, except
   a `Bring`, which carries only a picture's name.
3. **Send less.** Snapshots go out whole. People change every tick, walls and furniture seldom: send
   those by a revision, as a control message or as a second kind of snapshot.
4. **Smooth movement.** The client already draws between two steps; it has to do so between snapshots.
   Predicting is not needed: people act by themselves, and an order may take a moment.
5. **Pictures.** They are up to 256 KB and have no way through game-server today. They are named by
   their contents, so a client can ask for one it lacks and check what it gets.
6. **Players and rights beyond the owner.** Guests may use and talk and not take, sleep or build
   (Q6). Housemates, and hosts who allow single guests more, are still to come.
7. **Time with several players**, which is an open question as well.
8. **What goes on without its players.** Bills, wages, wishes and forgetting run by the world's clock.
   A home that sleeps while its people are away has to stop them too, or it comes back to debts
   (Q21.i6).

## What has to change for a neighbour to be another player

In the simulation nearly nothing: a second player joins with `World::join` and the household is theirs.
From then on it buys nothing and asks nobody over by itself, and what is offered to it waits a day for
its player's answer instead of being decided by taste (a test plays both sides). What is missing:

1. **Who is asked.** An invitation is still answered by the person asked, at once, whoever plays them,
   and their player can decline it afterwards. That is right for somebody who is away and rude to
   somebody who is there (Q24.i7).
2. **Away or gone.** `is_played` knows a seat that is taken or not. A player who is away for an evening
   would come back to furniture they did not buy. It needs a third state, in which the home sleeps or
   goes on without spending (Q21.i6, Q27.i7).
3. **What one sees.** The client has all homes, their money and what everybody thinks of everybody.
   `snapshot_for` should leave out the purse and the feelings of others.
4. **Time.** Building pauses the world, and the slowest wish counts: with neighbours who are players
   nobody may stop the street (Q11).
5. **Pictures in other homes.** A painting with a player's picture as its motif already travels with
   it by name (`Household::shown`); its bytes need the way of point 5 above, and somebody has to have
   allowed them (Q4).

## What game-server lacks for this

- A way to send large, immutable data (pictures, later models) by its id.
- Snapshots by difference, or per part. They fit whole, but 3 KB for each home ten times a second is
  much more than what changes.

These are to be filed there when the adapter is written and has a minimal case to show.
