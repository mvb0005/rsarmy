# 09: Chat market — desks advertised and found in game chat

User, 2026-11-22: "use public chat. We can ask near a desk if anyone is able to trade us X and the desk can respond or
trade. If the desk that the user is looking for is not there and another bot knows that it can respond in game chat
(X courier is on its way) and DM the account that would service the request."

## Why
Desk queues live in one rcarmy process (`desk.rs`), so a partner must run in the owner's pod. Every pod's bots share one
world, and the world already carries chat. Chat is a coordination channel that crosses pods (public chat is local, private
messages go through the friend server, which spans every world) and that a human in the client can read and join.

## The three messages
Public chat (seen by players within ~15 tiles; PLAYER_INFO's CHAT mask, `server/engine/src/network/rsbuf/info.ts:248`):
- **ask**: a bot near a desk spot says `wtb <item> <n>` ("want to buy", i.e. "who can trade me N of item") or
  `wts <item> <n>` ("I have N to give"). Items are named, not ids: names survive content changes and a human can type them.
- **answer**: a desk owner in earshot that can serve says `<asker> trade me` and queues the asker on its desk
  (`desk.rs` as today: the trade itself is unchanged, tick-exact, and still by OPPLAYER trade request).
- **relay**: a bot in earshot that knows who serves it (and isn't that servicer) says `<asker> <servicer> on its way`, and
  private-messages the servicer `job <asker> <wtb|wts> <item> <n> <x> <z>`. The servicer walks to the asker, then
  answers as above.

Grammar limits (WordPack, `server/engine/src/wordenc/WordPack.ts`): ≤ 80 chars, lower case, digits and
`!?.,:;()-&*'@#+=£$%"[]` only — no `_`, so item names use spaces ("iron ore", "coins"). Names with spaces are
disambiguated by `n` being last.

## Who knows who serves what
A **directory**: `item → [(desk, owner, pod, spot)]`. Owners are already the singleton roles the control plane puts in
Leases (`docs/toolkit/control-plane.md` §Lease), so the directory is "list the desk Leases + each desk's DeskSpec load".
Every pod reads it (a few hundred bytes, refreshed every 30 s). Until Leases exist, each pod's status JSON (`GET /status`
on :9300) already lists its desks and owners: the feed sidecar merges them today, so the directory can start there.

## Guards
- **Rate**: one ask per bot per 30 s; one answer or relay per request (first speaker wins; others hear it and stay quiet).
- **Spam / mute**: the engine's `socialProtect` and mutes apply (`MessagePrivateHandler.ts:13`); a bot that sees no
  delivery receipt (its PM echoed back) falls back to walking to the desk spot.
- **Friend list**: private messages need the target on our friend list (capped): add on demand, remove after the job.
- **Trust**: answer only bots in our roster (a human asking gets a polite reply, not goods) — the scope rule stays: our
  own server only.
- **Not for the crafter**: Runelord's 8-tick cycle stays in-process; chat latency is ≥ 1 tick.

## Phases
1. **Wire**: rs-proto send MESSAGE_PUBLIC (colour/effect + WordPack), decode PLAYER_INFO's CHAT mask into
   `World.heard: [(speaker, text, tick)]`; MESSAGE_PRIVATE send/receive; FRIENDLIST_ADD/DEL. Unit tests against the
   engine's packers. A `chat` log line per heard message (so a deploy shows bots hearing each other).
2. **Ask and answer at one desk**: `coin_out` (Treasurer) answers `wtb coins <n>` from any roster bot in earshot, instead
   of the in-process queue for those askers. Proves the loop live with both sides in one pod.
3. **Directory and relay**: the directory from the merged status; relays + the `job` PM; first cross-pod user: a
   `swarm-wood` woodcutter short of fare coins asks at Lumbridge, Hal Forger (`swarm`) is relayed and walks over.
4. **Every ToPartner/ToOwner desk** speaks the protocol; the in-process `queue` remains only as the owner's ordering of
   answered askers. Delete the per-job "walk to desk and wait" code each desk replaces.

## The private-message meet (2026-11-25)
User: "the accounts that wanted the feathers would DM the steel bot and ask them to meet at their closest bank (which
they then DM back)". Built into `chatmarket.rs` (`meet_tick`, `want_step`), feathers first:
- **Wanter → holder** PM `wtb feathers <n>`. The holder is the nearest online Steel whose known stock (pack + bank,
  noted every think in `STOCK`) covers `n` and that isn't on a quest step.
- **Holder → wanter** PM `meet <bank>` (the bank nearest the holder: the webwalk render to any bank when it is cached,
  else straight distance with dungeons mapped up), or `no feathers`. A holder answers only at a safe moment: no fight
  target, not on a quest step, no trade window.
- Both go there. The wanter owns a ToOwner desk at the booth (`meet:<wanter>`, law_in's shape). The holder withdraws its
  stack, gives `n` as the desk's partner, and puts the rest back. The wanter PMs `got feathers <k>` and deposits them
  (bank to bank).
- Fallbacks: no reply within ASK_WAIT, or `no`, means the next holder. A meet with no trade within 10 min also means the
  next holder. With no holder left, the wanter buys at Gerrant's shop (Port Sarim), up to 300.
- Engine facts (rev 274): a PM reaches any online account, with no friend-list or private-chat check
  (`FriendServer.ts sendPrivateMessage`). So the meet adds no friends: an add costs a DB row and the tick's one
  social packet. The sender gets no echo, and a recipient that decodes to `invalid_name` bans the sender for 48 h, so
  only exact roster names are PM'd.
- Consumer: Steels training Fletching make headless arrows (15 xp per use, 1 per feather) from their shafts, using banked
  feathers when they have them, else a meet. The `meet_test: "<Steel>"` control key forces a 300-feather meet.
- Logs: `PM <from> → <to>: …` on both sides, and `MEET <bank> …` at each step.

## The pantry (2026-11-25)
User: "Should we have a desk for banking the food and doling it out to the chefs?" … "Can we make it use chat as well" …
"make it only deal in notes which are then unnoted by the chefs" … "the fisher banks the fish and only trades them over
when there are enough". This is the second public-chat desk, in `pantry.rs`, on the same `chatmarket` pieces as the
treasury: `asker_tick` (by desk and direction, with the pure `ask_step`) and `owner_listen` (the owner's half, shared with
`coin_out`).
- Items: `raw lobster`, `raw tuna`, `raw swordfish`, `lobster`, `tuna`, `swordfish`. Every trade moves the item's note
  stack (cert = obj + 1).
- **Fisher → owner:** `wts raw lobster <n>`, once its own bank held 200 and it withdrew them as notes. The owner answers
  `<fisher> trade me` (ToOwner desk `pantry_in`).
- **Cook → owner:** `wtb raw lobster 200`. The owner answers `<cook> trade me` (ToPartner desk `pantry_out`, at least 100
  notes), or `<cook> no raw lobster`. `OnNo::Wait(60 s)`: the Cook waits and asks again, without the queue fallback.
- **Cook → owner, cooked:** `wts lobster <n>` with its banked cooked fish as notes, once it has 200.
- **Cook fishing:** while the pantry's raw stock is under one stack, the Cooks fish and say `wts raw lobster <n>` like
  Fishers. They cook again at two stacks.
- `taken` (first speaker wins) only counts answers said at or after the ask's frame.
- Unnamed speakers: after a hot reload, a player who was already in view is heard as `pidN`. `owner_listen` maps the index
  to the online roster bot that holds it.
- The fallback is unchanged: no answer in ASK_WAIT, and the asker joins the desk queue.
