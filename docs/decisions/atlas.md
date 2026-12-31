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

- **D2.i6** (owner, 2026-12-26, for all the new games): "continue developing my new games, use
  subagents. Focus on coherent and nice game mechanics, not so much on graphics here"

- **D3.i10** (owner, 2026-12-30): "Introduce some more assets and possibilities to this game."

- **D4.i10** (owner, 2026-12-30; answers Q12, in place of A2's place for the models): "I think we
  shouldn't commit models to asset-tooling anymore, because it will bloat the repo. We should let the
  models be in household or create special kits and push them to moenarch-games, if we are dealing with
  shared assets."

- **D5.i11** (owner, 2026-12-30, on the separate `household-kit` once this game had its models here):
  "I think the household items are so generic, we can let leave them in their own kit for now"
- **D6.i11** (owner, 2026-12-30): "We don't need legacy support for past save states, during our
  experimental development, do not concern yourself with previous states and migration and all that"

What people need and live for (owner, 2026-12-31, in one conversation):

- **D7.i12** Something like Maslow's pyramid in its general idea, but tuned to the game and with a more
  reasonable order: Maslow is "too centered on the individual" and does not take conformity into
  account. "In a world where you can get kicked out your tribe, conforming to your people is as important
  as having access to food and shelter." People aspire "to build a family, to be part of groups, to be
  recognized and so on". "I don't think that having work as a passion makes sense": career, art and
  science are no drives of their own.
- **D8.i12** Whom one belongs to: "Primarily it is always your immediate family, then simply the social
  circles you dwell in". The street is one of the groups one can join, or not.
- **D9.i12** Where rules come from: the player sets those of the family; a circle has one or two from its
  purpose, and the rest come from who is in it.
- **D10.i12** How far exclusion goes: it eats into everything else (sleep, joy, work), and there is a way
  back. Nobody is lost for good.
- **D11.i12** Family (answers part of Q14): partners and relatives, and children who grow up. "I think we
  should go with B for now, C can come later", C being whole generations with ageing and death.
- **D12.i12** "lets start already and not make the mechanics too complicated"
- **D13.i13** The first home is a real family (the owner chose "A" from two proposals): Ines and Teo are a
  couple with a child, and Marlo is the grown-up younger brother who lives with them.
- **D14.i15** What work is for: money is to matter more, and "the breadwinner should get good feeling when
  his money is spent on things he values. Because it reinforces his purpose".
- **D15.i19** Relatives who live elsewhere expect to be visited (the owner chose "A" from three proposals).
- **D16.i21** Children get a body, clothes and movements of their own (the owner chose "B" from three
  proposals).
- **D17.i22** A tutorial: "some very basic tutorial. We should be able to start with 3-5 mechanics and then
  we should introduce a new one when needed, but not faster than every 5 minutes".
- **D18.i25** Families celebrate (the owner chose "A, then B" from three proposals): "birthdays and anniversaries
  that relatives and friends expect you to remember, and that bring people together".
- **D19.i26** Good dinners count for whoever earned them (the B of the same choice).

That is all the owner has said about this game. What follows from it is written as questions.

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
  and are more fun with others watching, which is what servers are for. *A first piece, as a proposal
  (2026-12-26):* what somebody paints can hang in the home, signed and as good as the painter, and
  with one of the player's own pictures as its motif. See Q22.i6. *Since 2026-12-30* (after D3.i10, which
  leaves open what comes first) there are first forms of all three: Q29.i10, Q30.i10 and Q31.i10.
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
  *Since 2026-12-27:* that recommendation is what is implemented for now. A guest may sit, eat what is
  on the table, read, watch, use the toilet, talk and show or be shown something; beds, the kitchen,
  the shower, and earning with what stands there are the household's. Hosts send guests home.
- **Q7** Does the player direct a household from above, or are they one person in it? *Interim:* from
  above, any of the household's people. *Recommendation:* keep this alone; on a server let each
  player also choose one person as theirs, whom only they direct.
- **Q8** Which needs and traits do people have? *Interim:* food, sleep, washing, toilet, fun, company
  and ease; ten traits, two or three each, which change how fast a need falls and what somebody
  likes to do. *Recommendation:* keep the seven needs, and add depth through traits, skills and
  memories rather than more bars. *Since 2026-12-26:* three skills, and what somebody remembers
  another for (Q19.i6); no new need. *Since 2026-12-30:* six skills, with music, woodwork and gardening.
- **Q9** How free are people? *Interim:* they decide for themselves whenever nobody has told them
  anything, and drop what they were told only when a need becomes dire. It cannot be turned down.
  *Recommendation:* a choice a household makes among three: as now; only needs, no pastimes; and only
  what they are told, except to save themselves.
- **Q10** How do work and money go? *Interim:* a job has weekdays, hours and a wage; whoever works
  leaves the lot and comes back. Food, bills and furniture cost money. A painting sells for a little.
  *Recommendation:* leave it that simple until Q2 is answered; money earned by what people make would
  say more about them than a career ladder. *Since 2026-12-26* work has four steps and money can run
  out (Q17.i6, Q18.i6), against that recommendation: without either, no choice made a difference
  after a month.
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
- **Q16.i6** Who chooses what somebody wants for themselves? *Interim:* they do, by their traits, what
  they are good at and whom they like: one wish at a time, met in one to four weeks, and given up when
  nothing comes of it for 24 days. The player can help or not, and not pick another.
  *Recommendation:* keep that they choose, and let the player pick among three when a wish has come
  true, so that a life is shaped together.
- **Q17.i6** How far does work go? *Interim:* four lines of work (archive, kitchen, sign workshop,
  buses) with four steps each. A day counts for or against somebody by sleep, spirits, being on time
  and skill, and the player chooses line and hours. *Recommendation:* keep it to these, and add lines
  only with a skill or a thing at home that belongs to them; work itself stays out of sight. *Since
  2026-12-30:* three more, each with its skill: a joiner's, the concert hall and a plant nursery.
- **Q18.i6** How hard is it to be short of money? *Interim:* bills come on Sundays and grow with what
  stands in the home. The shop gives credit, so nobody starves. After four days of debt the dearest
  piece nobody needs to live is taken each day, never beds, kitchen, bath, or what somebody made or
  brought. Whoever has no work then looks for some unasked. The first home begins with 900.
  *Recommendation:* keep it. It can be recovered from and hurts enough to plan for; a gentler setting
  that takes nothing could be a choice for a household (as in Q9).
- **Q19.i6** What do people remember of each other? *Interim:* a liking that settles back towards how
  well they suit each other when nothing happens, and the last thing that moved it: a talk, a dinner,
  dishes left standing, being woken, being shown something. Whoever likes another too little shows
  them nothing, and cooks for nobody they cannot stand. *Recommendation:* later a few remembered
  events for each pair in place of only the last, once people meet across households. *Since
  2026-12-27:* that is what is implemented: up to four things each remembers of another, the weightiest
  stay longest, each fades, and all of them are shown. Sharing a table counts for everybody at it.
- **Q20.i6** Does what is not practised fade? *Interim:* after five days without it, slowly, and the
  higher the skill the faster; and after two hours in a day more of the same teaches little.
  *Recommendation:* keep both. They are what makes nobody good at everything.
- **Q21.i6** Do people go on in life when nobody plays? *Interim:* yes, they follow their own wishes
  and get somewhere, more slowly and less evenly than with a player. *Recommendation:* keep it for one
  household; on a server a home whose players are away should stand still (see Q11).
- **Q22.i6** What may hang on a wall that people made themselves? *Interim:* paintings. Each carries
  who made it and how good it is, gives the room charm by that, travels with the home's file, and
  shows either a landscape the game draws or one of the player's pictures as its motif. The street
  buys them too, for less with each one sold in a short time. *Recommendation:* the same rule for the
  next things made at home (a shelf, a dish for the street, a song), before the imports of Q3 widen.
  *Since 2026-12-30:* stools and shelves follow the same rule.
- **Q23.i7** What is a street, and who lives in it? *Interim:* a new game has four homes on one clock:
  the player's and three the game brings along as ordinary home files (a tidy couple, a painter and a
  bus driver, and somebody alone with nearly nothing). An opened file moves in as a further home, and
  the player can live at any of them. *Recommendation:* keep four; on a server every home belongs to
  a player and the game's own fill what is empty.
- **Q24.i7** Who decides whether people meet? *Interim:* people go next door by themselves when they
  are lonely, bored, curious or wish for it; the household says who comes in unasked (anybody, friends,
  nobody); a player can send somebody over or ask somebody for the next evening, and whoever is asked
  answers for themselves, by liking, work and what is owed. *Recommendation:* keep it. On a server a
  player's people should accept only what the player has allowed beforehand, as nobody may be there
  to ask.
- **Q25.i7** What does one household owe another? *Interim:* a visit counts one to three by what was
  put on the table, a gift more, a loan one; it is forgotten by one a day. Whoever owes much is shy
  of coming, is let in only by close friends, and pays a little more for what the other made.
  *Recommendation:* keep it as the reason to host and not only to visit, and never show it as a score
  beyond the words there are now.
- **Q26.i7** On what terms do made things pass between homes? *Interim:* given, lent for two weeks or
  sold, only while somebody of both is together. A gift wins the whole household, a loan a little, a
  sale brings more than the street pays and cools things slightly. A home takes less the more it has
  from the same hand, and one loan at a time from each neighbour. Another player's household is asked;
  one nobody plays answers by taste and money. Only what people made can pass, not bought furniture.
  *Recommendation:* keep it for the next made things (Q22.i6); for pictures players import, decide
  first who is responsible for what hangs in somebody else's home (Q4).
- **Q27.i7** May a household nobody plays change its home? *Interim:* yes, a little: it buys one useful
  piece a day when the bills are covered, first something to do, then something to sit on, and builds
  and sells nothing. One that is played is never touched. *Recommendation:* keep it for homes without
  a player; the home of a player who is away should stay as they left it (Q21.i6), which needs the
  server to know the difference.
- **Q28.i7** Do wishes depend on other homes? *Interim:* two new ones do: dinner with guests at four
  evenings, and three things of one's own hanging in other homes; and being close to somebody may be
  about a neighbour. They cannot be met with the door shut. *Recommendation:* keep them, and let a
  household on its own be offered none of them.
- **Q29.i10** What does a garden ask and give? *Interim:* a vegetable bed is sown, wants water about once
  a day and can be picked after four or five days; an apple tree bears once in about a week. Three days
  without water, or left ripe for longer, and it is lost. A harvest goes into the household's larder and
  makes dinners cheaper and better; it cannot be sold, does not spoil there, and there are no seasons
  and no weather. *Recommendation:* let a harvest be given to a neighbour next, as made things are
  (Q26.i7), and add rain before seasons.
- **Q30.i10** What does music do to a home? *Interim:* whoever is in the room hears it. Played well it
  gives joy and company, draws people who only while their time away, counts for guests, and is
  remembered; a beginner grates on the others. *Recommendation:* two or three who practise together as a
  band next, playing for the street on a day that is announced; on a server that is a reason to meet.
- **Q31.i10** What may people build for their home? *Interim:* stools and wall shelves, as good as their
  maker, put up by themselves where there is room; two of each by their own will, as many as the player
  asks for. *Recommendation:* a few larger pieces that take several days and more than one person,
  chosen by the player beforehand, and only then things that change what a room is for.
- **Q32.i12** What do belonging and conformity look like in play? *Interim* (after D7.i12 to D10.i12): how
  somebody stands is what the others think of them, with no score of its own. Four circles meet once a
  week out of sight, and expect one to come; the more orderly their members, the less they forgive. A
  home can have three rules. The family counts first, relatives in other homes included. Whoever
  feels their place slipping tries harder to do what is expected. *Recommendation:*
  a meeting that is seen next, such as the choir singing in somebody's living room, before
  any more circles or rules.
- **Q33.i13** How does a family come about, and how does a child grow up? *Interim* (after D11.i12 to
  D13.i13): two grown-up people who are fond of each other become a couple when one of them says so, and
  marry when they are close; whoever is asked moves in, or else the one who asks. A couple who come to
  dislike each other part, and share the home until somebody marries elsewhere. A married couple can
  have a child, born or adopted, who comes after three days, old enough for school: the first years are
  passed over. Four weeks later they are grown up, with one trait of a parent's and one that the rules of
  the home have left. Children go to school, cannot cook or earn, and have one body between them, whatever
  they grow into. A parent never turns from their child. *Recommendation:* keep it, and the first years
  later.
- **Q34.i13** Who may become a couple? *Interim:* grown-up people who are not related and have nobody.
  Whoever was a child in this game finds somebody only among those who were children at the same time and
  in another home, never among those who were grown up then. Nobody of a home that is played becomes a
  couple, marries or has a child unless the player says so. *Recommendation:* keep it.
- **Q29.i9** What does a household get out of having people over? *Interim:* whoever had a good
  evening gives one thing back. If somebody of the house is in the same line of work and not above
  them, a word there, worth more the higher the guest stands. Else three quarters of an hour of what
  somebody of the house strives to learn and the guest knows better. Else half of what their helping
  cost. What was given is remembered, and until that has faded the same guest only brings that half.
  The dinner is owed for all the same (Q25.i7), so whoever is asked every evening soon finds it too
  much. *Recommendation:* keep it: it makes who lives next door and who is at home the question, and
  not how often one invites.
- **Q30.i9** How much of that does the player see? *Interim:* all of it, in plain figures: the menu to
  ask somebody over says how good the dinner is likely to be, what each guest's helping costs, and
  what they may bring or why they will not come; the street panel says it again for whoever is
  expected, and what the last evening cost and brought. *Recommendation:* keep it. What a guest *thinks*
  of the house stays in words (Q25.i7).
- **Q31.i9** Can one have guests every evening? *Interim:* yes, but a good evening is felt for a
  day, and a second one before it has faded lifts nobody; whoever is not sociable would like an
  evening off and says so. The wish for dinners with guests counts no two evenings running.
  *Recommendation:* keep it, as a reason for evenings off that depends on who lives there.
- **Q32.i9** What makes long work a life worth choosing? *Interim:* besides money: a day at which
  everything spoke for somebody sends them home content, long days teach more and short ones less,
  and come with supper, whoever is up to their work is not bored there (at the buses: whoever comes
  rested), and neighbours in the same line of work get to know each other there. *Recommendation:*
  keep it, and leave work out of sight (Q17.i6).
- **Q33.i9** By what is a way of living judged? *Interim:* by five goods that count alike: what the
  household owns, how its people feel, wishes met, warmth with the neighbours, skills. Scripted
  households with a single habit are ranked at each, in every home of the street and on seeds the
  rules were not tuned on; none may be first or last everywhere, and one that mixes habits should do
  better than each of them. *Recommendation:* keep it as the yardstick for changes, and never show it
  to the player: which good matters is theirs to say.
- **Q35.i15** What does somebody value who earns? *Interim* (after D14.i15 and D8.i12): what does good to
  family at home first, then to a friend there, then to themselves. A piece does somebody good if it is
  a better bed or seat than they have or a stove they lack, if they need it for their wish or their work,
  if it makes a dull room pleasant, or if they are a child and it is something new to play with. The purse
  knows whose wages lie in it and spends them before savings. Every $40 of somebody's own that goes into
  such a piece is felt for a day, up to a week; paying the bills for somebody dear counts for less.
  Meanwhile work goes better and does not bore them, and whoever the piece is for remembers it of them.
  Dinners count since D19.i26: Q40.i26. *Recommendation:* keep it.
- **Q36.i17** When is a room built for somebody? *Interim* (after Q35.i15, which the owner agreed to
  follow up): what goes into walls, doors, windows, paint and floors is remembered as the wages of whoever
  earned it. When somebody then has a room of their own, closed, with a door, and slept in by nobody but
  them and their partner, or theirs gets better than it ever was, whoever paid is glad of all they put in.
  It may come when the last wall stands, when the bed is moved in, or after the first night there. Paint in
  a room that is nobody's own gladdens nobody, and what is torn down and built up again is no news.
  Neighbours build no rooms for each other yet. *Recommendation:* keep it.
- **Q37.i19** What do relatives who live apart expect? *Interim* (after D15.i19): some time for each other
  once a week, in either home. A good talk counts, dinner at one table, a game or a lesson; being in the
  same house does not, for the street's people are at each other's homes every other day anyway, and neither
  does a circle's meeting. From the fourth day they look for a way themselves, and to have time again does
  both good. On the seventh the game says so. After that they miss each other, and think a little less of
  each other every night, up to a limit. It holds for both, whosever fault it is, and only while they do
  not dislike each other. Among relatives nobody counts who owes whom. *Recommendation:* keep it.
- **Q38.i22** What does a new player meet first, and what later? *Interim* (after D17.i22): four things at
  the start: looking round, choosing somebody, telling them something, and time. Then seven, each when the
  home calls for it: wishes, building, the money, the neighbours, getting on at work, circles, and families.
  Five minutes of playing at least lie between two of them; time that is paused does not count. What nothing
  calls for comes after twelve all the same, so that nothing stays hidden. Until its turn a thing has no
  button, but the game goes on by all its rules: bills are due and neighbours call. It can be skipped at any
  time and begun again in *Help*, and belongs to the player, so a new game does not start it over.
  *Recommendation:* keep it, and watch somebody new play before adding more to it. Days to celebrate have come
  since (D18.i25) as an eighth, once the neighbours are known and such a day is near.
- **Q39.i25** How are days celebrated? *Interim* (after D18.i25): everybody has a birthday and every married
  couple a wedding day, and both come round every 28 days, which is as long as a childhood: a child is grown up
  on their birthday. Whoever congratulates, gives something they made or sits at a table with a cake on it has
  thought of the day, once; each of them is felt for half a day. A cake is baked by whoever cooks from five
  o'clock on where the one whose day it is lives, is a guest or is expected; it costs $12. Grown-up family who
  they like and who let the day go by are thought less of, on a wedding day only the other one of the couple;
  friends are welcome and not expected. People see to all of it themselves, but the careless forget. From two in
  the afternoon nobody of a home that celebrates goes out for company, and its people are not to be had for
  another evening, but by family of whoever is celebrated.
  Nobody there eats from three on until there is the cake, and it is not begun before everybody is home, or six.
  Relatives elsewhere keep a birthday's evening free, may drop in from five on, and stay for the cake.
  *Recommendation:* keep it, and leave out presents from a shop: what one makes says more.
- **Q40.i26** When does a dinner count for whoever earned it? *Interim* (after D19.i26, like Q35.i15): when
  their wages paid for some of it, it is a good one, and somebody they hold dear sits down to it in company,
  whether they are there themselves or not. One pot gladdens once. It is felt into the next day of work, which
  goes better for it, but it is half as much as a bed or a room, and those who eat remember the cook for it and
  not the earner. Poor food, eating alone and a bite from the fridge do nothing. *Recommendation:* keep it.
