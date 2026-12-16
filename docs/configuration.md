# Configuration reference

World, host and portable-client settings use camelCase in JSON and snake_case
in Rust. Omitted fields use constructor defaults; unknown fields are rejected.
Durations are seconds unless named `Ticks`; distances are world units.
World `Config` supports core-only builds; host and portable-client configs need
the default-enabled `networking` feature. [Limits](#limits) explains the bounds.

| Entry point | Configuration object |
| --- | --- |
| `host --config FILE` | `HostConfig`, with `simulation.world` holding world settings. |
| `client`: `{"op":"simulation","config":{...}}` | `SimulationConfig`, with nested `world`. |
| `serve`: `{"op":"reset","config":{...}}` | World `Config` directly. |
| `client`: `{"op":"network","config":{...}}` | `NetworkConfig` for a real WebSocket connection. |

Every world `Config` object also accepts a [`preset`](#presets).

## Timing and ping

- `world.dt: 0.007`: physics advances every 7 ms, about 143 ticks/s.
- `decisionTicks: 6`: virtual-time bot decisions and host background bots use
  a nominal 42 ms cadence; processing can delay a decision. Remote clients choose
  their own decision interval.

See [packet timing](server-rules.md#packet-timing) for per-family release rules
and shared minimap/leaderboard phases. Their default periods reproduce measured
official means, not an exact recovered scheduler.

Ping measures round-trip time. Native clients ping automatically after setup,
with at most one outstanding. Hosts configure socket delay with `players.latency`
and bot link/processing delay with `bots.latency`. Socket delay defaults to zero;
real players already incur network and compute time.
[Same-tick replies](server-rules.md#packet-timing) normally
add up to one physics tick (7 ms by default); OS scheduling and load can add more.

For virtual-time bot runs, `latency.roundTripSeconds: [0.06]` models a 60 ms base
round trip, split evenly unless `uplinkShare` changes. Scheduling, variation and
pauses affect measured RTT. Adding delay at both ends of a real connection adds
both delays.

## HostConfig

| Field | Default | Meaning / limits |
| --- | --- | --- |
| `bind` | `"127.0.0.1:8766"` | Literal IP and port; `--bind` overrides it. |
| `seed` | `1` | Unsigned 32-bit simulation seed. |
| `worldThreads` | `1` | Threads that step the world, at least 1. Above 1 the world gets its own pool of that many threads, separate from `bots.threads`, and ticks with at least 4,096 living snakes split across it with identical results. See [large bot worlds](hosting.md#world-threads). |
| `viewThreads` | `1` | Threads that build per-player updates after each world step, at least 1. Above 1 views get their own pool of that many threads, separate from `worldThreads` and `bots.threads`; frames are identical. See [view threads](hosting.md#view-threads). |
| `maxTick` | `null` (fixed ticks) | Optional maximum physics tick in seconds, finite and at least `simulation.world.dt`. Both endpoints must satisfy the world's dt limits (including the sliding-boundary limit). See [tick stretching](raw-server.md#vps-use). |
| `players.max` | `4` | Reserved socket slots; at least 1. |
| `players.latency` | Zero added delay | Server-side link delay added to socket connections; both processing fields must be zero. |
| `ownerKey` | `null` | Optional host key: 1–23 printable Latin-1 characters without whitespace. Keys under 6 characters warn. Debug output redacts it; see [owner key](#owner-key). |
| `bots.count` | `4` | Shorthand for one group of this many bots, named after `bots.behavior`. |
| `bots.behavior` | `"forager"` | `forager`: A4 food seekers on worker threads. `center`: steer to the arena center. `follow`: steer at the owner's head every tick, with no avoidance, so bots can kill the owner; needs `ownerKey` and acts as `center` while no owner is alive. `center` and `follow` need a world without circular spawning, so not Battledome. |
| `bots.groups` | One group from `count` and `behavior` | Instead of `count` and `behavior` (not both): a list of `{"name", "behavior", "count"}`. `count` is required; `behavior` defaults to `forager` and `name` to the behavior. Names are unique, 1–24 printable ASCII characters without spaces. |
| `bots.capacity` | Sum of group counts | Reserved bot slots; at least the sum of counts. Groups can grow up to it [while the host runs](hosting.md#change-bots-while-the-host-runs). Players + capacity must be at most 65,535. Idle slots do not enlarge the arena. |
| `bots.joinPerSecond` | `null` (all at once) | Positive rate at which missing bots join, for all groups together. With it, a host starts without bots and ramps up. Respawns are never delayed. |
| `bots.threads` | `2` | Forager worker threads, apart from simulation and sockets; at least 1 when `bots.capacity > 0`. At most `bots.capacity` start. |
| `bots.latency` | Zero added delay | Forager link and processing delay. |
| `simulation` | Defaults below | Host derives `agents` and `controlledSlot`; `recordWire` must be false and `latency` must stay at its default. |

See [hosting](raw-server.md) for TLS, connection limits and supported messages.

The host applies [population sizing](#population-sizing) to the starting bot
count; reserved player seats and idle bot slots do not enlarge it. An official host with no
bots starts at radius 670. Connected players then contribute to live occupancy.

### Owner key

The owner joins with a nickname that ends in `!` plus the exact, case-sensitive
`ownerKey`. The host removes that final marker and any spaces directly before
it; nothing else changes. With the key `bananatest`, `Name !bananatest` shows as
`Name`, `Dutch Stare !!bananatest` as `Dutch Stare !`, and a name of only spaces
and the marker as an empty name. Any other name, such as `Name!wrong`, stays as
typed and is not the owner. The 24-character nickname limit applies to the name
as typed, marker included. The marker is removed at login for every supported
login layout, before the name reaches the world, packets, leaderboard,
recordings or logs.

The newest playing session that presented the key is the only owner; an
earlier owner session becomes an ordinary player. After the owner dies or
disconnects there is no owner until a session presents the key again. Without
`follow` bots the key only removes the marker.

### World-thread bots

`center` and `follow` bots run on the world thread: no bot clients, worker
threads, frames, latency model or broadcasts to bot slots. They respawn through
the ordinary spawn search on staggered six-tick decisions. Center bots re-aim
on those decisions; follow bots with a living owner re-aim every tick. See
[bots that follow the owner](hosting.md#bots-that-follow-the-owner).

## SimulationConfig

Used directly by `SimulatorBackend`, or nested under `HostConfig.simulation`.

| Field | Default | Meaning / limits |
| --- | --- | --- |
| `world` | `Config::official(1)` | World settings below. |
| `delivery` | `"responsive"` | When visible state is sent, separate from link latency. `responsive` sends a changed wanted heading, speed or mass in the next frame, while a snake turning toward an unchanged target still reports every six ticks; `official` keeps the measured per-family pacing. Train bots meant for official servers with `official`. See [packet timing](server-rules.md#packet-timing). |
| `agents` | `1` | Slots, 1–65,535; overridden by the host. |
| `controlledSlot` | `0` | Bot-controlled slot, less than `agents`; overridden by the host. |
| `decisionTicks` | `6` | Physics ticks per bot decision, at least 1. |
| `minimapIntervalSeconds` | `2.504` | Positive finite period of the server-wide minimap clock. |
| `minimapSide` | `null` (automatic) | Received protocol-19 minimap resolution: 256 for pit worlds, 136 otherwise. An integer 1–512 overrides it. The stock client draws at side + 24 pixels; rasterization remains approximate. |
| `leaderboardIntervalSeconds` | `3.008` | Positive finite period of the server-wide leaderboard clock; the first board waits for it. |
| `localRecords` | `false` | Opt into world-run records and victory-message entry; official qualification rules are unknown. |
| `latency` | Zero added delay | Link and processing for all simulator agents; on hosts use `players.latency` / `bots.latency` instead. |
| `recordWire` | `false` | Retain wire records; drain regularly. Unavailable on the host. |

Incremental updates send at most three new body anchors per snake per tick.
When `world.dt × 437.5 ≥ 126` world units, boosting snakes can outrun this window;
full resends preserve correctness at extra bandwidth cost and configs warn.
All possible arena radii must be at most 32,000 (an encoding-margin
[policy](#limits)), so a seat-following official arena keeps official density
up to 2,281 seats. More seats need a fixed radius and play denser. Prey require `round(speed × 32) ≤ 65535`,
`round(turnRate × 8) ≤ 65535` and a largest attainable 0.2-grid size ≤ 51, the
appearance packet's maximum. Endpoints may exceed 51 if all attainable sizes
fit (for example, `size: 51, maxSize: 51.01`).

## World Config

| Field | Default | Meaning / limits |
| --- | --- | --- |
| `radius` | `670` | Initial arena radius after startup sizing; positive, finite and at most `1e150`. Live radius is separate runtime state. |
| `dynamicRadius` | `true` | Follow occupied seats (`670 × sqrt(max(occupied, 1))`): grow at once, shrink at at most 23.4375 units/s, moving only outside a 3% dead zone of the current radius. Food/refill/prey targets follow live area. A product model, not an identified official law. Sandbox and explicit JSON `radius` default to false; Battledome uses its [circular floor policy](#battledome). |
| `sizeToPopulation` | `true` | Runtimes enlarge this arena to fit their population at creation, scaling food target/refill with area. Sandbox, Battledome and explicit JSON `radius` default to false; an explicit flag overrides that choice. See [population sizing](#population-sizing). |
| `vision` | `1500` | Positive finite snake/prey coverage radius; an approximation, not a measured official threshold. Food has separate sector interest. |
| `foodCount` | `109` | Refill target/startup placement attempts. Admission limits can reduce placement; memory bounds it. |
| `ambientRefillCountsAllFood` | `false` | Count all pellets toward the refill target; otherwise count only ambient food. Does not cap death/boost drops. |
| `foodOnlyInsidePit` | `false` | Requires `pit`. Restrict ambient, death and boost pellets to the live pit, scale ambient target/rate by its area fraction, and use the ordinary full-body death budget even at a size floor. Enabled by Battledome. |
| `ambientReplenishPerSecond` | `≈1.60456356` | Ambient placement attempts/s below target; finite, nonnegative and small enough that one attempt interval still changes the refill clock. |
| `dt` | `0.007` | Positive finite physics step. With sliding boundaries it must be below 16 / 437.5 ≈ 0.036571 s; steps outside the measured 6.94–7.07 ms warn. |
| `foodIndex` | `true` | Accelerate food lookup; disable for differential debugging. |
| `emitBoostFood` | `true` | Emit boost pellets; disabling preserves boost cost and random-stream consumption. |
| `speedModel` | `"retained_progress"` | Retained boost progress, or `"direct_speed"` for differential runs. |
| `prey` | Defaults below | Moving edible entities. |
| `radiusUpdates` | `[]` | Recorded `{time, radius}` samples applied at tick ends; times must be finite, nonnegative and strictly increasing; radii positive, finite and at most `1e150`. |
| `boundaryMode` | `"sliding"` | Approximate rim sliding, or `"hard"` for immediate boundary death. |
| `kiosk` | Defaults below | Provisional penalty for remaining in one area. |
| `deathFood` | Defaults below | Death-food admission limit. |
| `ambientFood` | Defaults below | Ambient-food admission limit. |
| `boostFood` | Defaults below | Boost-food admission limit. |
| `pit` | `null` | `{"radius": r}`, `0 < r < radius`: a one-way inner boundary; entry allowed, exit lethal. Uses the head center's swept path; see [Battledome](#battledome). |
| `spawn.mode` | `"official"` | `"official"`: straight two-segment newborns and official spawn admission. `"circular"`: curved newborn bodies, anchors 42 apart and tangent heading; uses the [circular admission policy](#battledome), with strict waiting. |
| `spawn.minRadius` | `null` | Optional nonnegative finite inner spawn radius in `"official"` mode; required in `"circular"` mode, where body chords must clear the pit (`minRadius > hypot(pit.radius, 21)`), stay more than 60 inside the wall, and leave a head-tail gap wider than newborn diameter, including rounding error. Deterministic `Placement::TestRing` stays on this circle in `"circular"` mode. |
| `spawn.maxRadius` | `null` | Optional positive finite outer spawn radius, at least `spawn.minRadius` when both are set. In `"official"` mode, setting `minRadius` and/or `maxRadius` samples radius uniformly by area within `[minRadius, maxRadius]` clamped to `liveRadius - 100` (omitting both keeps the observed official radial grid). In `"circular"` mode, samples uniformly by area across `[minRadius, maxRadius]` (with the same pit/wall/gap bounds) and `null` keeps one circle. |
| `killScoreSeconds` | `null` | Positive finite rolling kill-score window, per slot across lives; `null` reads as 0. See [score semantics](#battledome). |
| `minScore` | `null` | Permanent integer displayed-score floor, 10–18,436,960; requires `spawn.mode: "circular"`. Converted to mass at world creation. The maximum is the score at the table's end, 430 segments; larger snakes display less, so growth could break a higher floor. See [floor behavior](#battledome). |

`radiusUpdates` overrides the model at each sample's tick. For recorded replay,
set `dynamicRadius` false to prevent model changes between samples. The controller
runs first, then all due samples override it, including exact time-zero samples
at construction. Recorded samples are never rate-limited. Config retains its
initial `radius` and ecology settings; with `dynamicRadius: true`, effective
ecology follows the resulting live area even on sample ticks.
`Simulator::radius()`, frame `radius` and snapshot `radius` report the
live boundary; `config().radius` and `snapshot.config.radius` retain the initial
setting. See [rules and evidence limits](server-rules.md).

### Population sizing

The host, `serve`/Python/C ABI resets and `SimulatorBackend` enlarge a smaller
initial radius to `670 × sqrt(population)` when `sizeToPopulation` is true.
Population is host bots at startup, `agents` per reset
world, or `SimulationConfig.agents`. Food target and ambient attempt rate scale with area.
A prey target at the official density keeps following it (68 prey for 484 seats);
other prey targets scale with area. Official worlds then follow occupied seats;
startup sizing and subsequent motion are product policies, not official radius laws.

Sandbox, Battledome and explicit JSON radii opt out unless `sizeToPopulation`
is explicitly enabled. Startup sizing never shrinks a larger supplied radius.
Rust callers choosing a custom fixed radius set both `size_to_population` and
`dynamic_radius` false. Resolved configs and checkpoints retain both flags.
Core `Simulator::new(WorldOptions { .. })`
construction preserves the supplied Config; `Config::official(n)` selects that
initial size directly. This resolved initial Config remains reproducible even
when later radius samples or the controller move the boundary. Adding or
respawning snakes does not reapply startup sizing.

### Official and sandbox

Both constructors return `Config`:

| Constructor | Result |
| --- | --- |
| `Config::official(n)` | Starts at `r = 670 × sqrt(max(n, 1))`; seat-following and runtime population sizing enabled; initial food target `floor(7πr² / 90,000)` and refill `0.1024πr² / 90,000` attempts/s (per 300×300 sector: about 7 pellets, 0.1024 attempts/s); prey target `max(1, round(πr² / 10,000,000))`. |
| `Config::sandbox()` | `Config::official(1)` with radius 1000, fixed boundary, food target 350, 5 ambient attempts/s and no prey. |

`Config::default()`, omitted JSON fields, `SimulationConfig` and `host` use
`Config::official(1)`. Both share provisional kiosk, food admission, rim sliding,
retained boost speed and initial radius models rather than exact official rules;
see [evidence limits](server-rules.md#defaults).

`n` initializes radius, food and prey targets without spawning snakes. The
arena then targets `670 × sqrt(occupied)`, where occupied seats are living
snakes plus dead snakes waiting to respawn: deaths and respawns don't move it;
joins, `retire` and dormant slots do. It moves only when the target differs from
the current radius by more than 3%, so a single join or leave at 500 seats
changes nothing while a few seats move a small world. Growth jumps to the target
in the next tick, so joining players never wait for space: a host starting with
4 bots at radius 1340 admits a burst of 30 players and grows to
`670 × sqrt(34)` at once. Shrinking moves 23.4375 units/s, far slower than a
snake. A 500→100 exodus takes 344.512 s and stops at radius 6907.16, inside the
3% band around the 6700 target; stopping short is intentional and needs no
saved state. This is our design, not an official law; no tested predictor
reproduces official multi-minute waves
([radius study](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/fidelity/2026-10-26-arena-radius/REPORT.md),
[default decision](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/fidelity/2026-10-26-arena-radius/SEAT-FOLLOWING.md)).

While `dynamicRadius` is true, effective food target and refill rate scale by
`(live radius / initial radius)²`. Custom prey targets scale by the same area
ratio (rounded); the official target uses its density formula above, including
the one-prey minimum. Zero targets stay zero. Refill preserves fractional attempt
credit as area changes. On shrink, pellets outside the wall are removed from
every origin, and surplus prey are removed in stable insertion order rather
than compressed against the rim. Food inside the wall is retained: admission,
pickup and death/boost drops mean actual density can differ from the target.
Growth refills through the existing attempt and prey respawn clocks.
With `dynamicRadius: false`, targets stay fixed and recorded shrinking radii
retain outside food as before. One snake is a deliberately small start;
runtimes with a known population apply [population sizing](#population-sizing).

Prey density is a working assumption, not a calibrated global population.
Received density of about 0.04–0.18 per million square units near recorded
recipients is a lead, not a census. The
[official-defaults report](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/fidelity/2026-10-23-official-defaults/REPORT.md)
records these choices' sources and caveats; official prey population is unresolved.

Decision settings belong to `SimulationConfig`, which wraps either world:

```rust
use slither_sim::{Config, client::{HostConfig, SimulationConfig}};

let simulation = SimulationConfig {
    world: Config::official(8), // Or Config::sandbox().
    ..Default::default()
};
let host = HostConfig { simulation, ..Default::default() };
```

### Presets

JSON `"preset"` selects a constructor's world: `"official"`
(`Config::official(1)`), `"sandbox"` or `"battledome"`. Fields given beside it
override it; nested objects such as `kiosk` merge field by field, and `null`
clears optional settings. Changing `radius` does not rescale food and disables
runtime population sizing unless `sizeToPopulation` is explicitly supplied;
it also disables seat-following unless `dynamicRadius` is explicitly supplied. Without
`preset`, omitted fields use `Config::official(1)`. Repeated keys keep their last
value because configs pass through a JSON value. Replies and snapshots print
resolved fields, not the preset name.

```json
{"preset": "battledome", "killScoreSeconds": 300}
```

### Battledome

`Config::battledome()` (`"preset": "battledome"`) is our custom mode, not an
official mode or community-server model. Its arena, pit, permanent 400-point
floor and free boost at the floor are design choices. Other mechanics inherit
`Config::official(1)`, including its
[provisional models](server-rules.md#defaults).

| Setting | Value | Mode rule and rationale |
| --- | --- | --- |
| Outer wall | `radius: 3584`, `dynamicRadius: true` | Base size through 32 seats; grows above it using the seat controller described below |
| Pit | Reference `pit.radius: 1784`; entry allowed, exit lethal | Scales with the live wall; the one-way rule is unchanged |
| Size floor | `minScore: 400` | Permanent minimum size, including newborns |
| Spawn band | Reference `spawn: { "mode": "circular", "minRadius": 2684, "maxRadius": 3400 }` | Both radii scale with the wall; at base size the outer tangent leaves 2.12 s at maximum boost or 5.04 s at normal speed before the 60-unit wall margin |
| Spawn body | 26 anchors, 42 units apart along its own circle, tangent heading | 400-unit body clearance and the circular safety checks below; wait when sampled poses fail |
| Kill score | `killScoreSeconds: 900` | +1 per credited kill for 15 minutes; retained across lives so death does not erase recent kills |
| Death food | Full ordinary body budget, including floor-size snakes and pit deaths | Keep only scattered pellet positions strictly inside the live pit; outer-wall deaths still drop none |
| Prey | `prey.count: 0` | Snakes only |
| Ambient food | `foodOnlyInsidePit: true`; reference full-arena `foodCount: 3138`, about 45.9 attempts/s | Multiply target/rate by `(pit / wall)²`: about 24.8%, or 777 placement attempts and 11.38 attempts/s at base size. `ambientRefillCountsAllFood: true` counts death/boost pellets too; inherited admission caps remain |

Battledome targets constant density above 32 seats:
`3584 × sqrt(max(seats, 32) / 32)`, about 5,069 at 64 and 5,667 at 80.
Seats count living players, retained dead players and, before host admission,
queued joins. Queue age never enlarges the arena. Pit and spawn band scale with
the wall. The existing controller grows immediately, shrinks at 23.4375 units/s
and ignores changes within 3% of the live radius.

The host first searches up to 4,096 poses with the preferred exclusions below.
Every chosen pose also clears outside heads' three-second inward routes by
300 units. After a request waits two world seconds, at most the first 256 draws
can also qualify for a directional fallback: 200-unit body/head clearance,
300-unit forward head paths over one second, and a 300-unit three-second
normal-speed runway toward the middle. Contact exclusions always dominate.
If the strict search fails, the best minimum body-clearance fallback wins.
This fallback reserves inward travel; it does not promise a clear three-second
tangent departure or arbitrary later turns/boosting. These provisional choices
have been approved in a 64-bot local playtest; the measurements below retain
the limits of the spawn model.

Waiting sockets still precede bots. At most one bounded search runs per tick,
with 14 ms between failed searches. Actual growth still waits for the latest
newborn's three-second departure window. Work is bounded, but exhausting both
tiers can still leave a request waiting. Initial simultaneous bot fills in the
current pilot take up to about ten seconds at 80 seats; ordinary respawns are
usually much faster. See the
[admission record](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/battledome/2026-10-27-arena-playtest/REPORT.md).

`dynamicRadius: false` keeps the 3,584-unit arena with the same admission tiers.
Other worlds with `dynamicRadius`, `spawn.mode: "circular"` and `minScore` use this capped
controller and proportional geometry; worlds missing any of them keep their
geometry. The protocol radius check follows the normal seat target, with no
queue allowance. Queue state remains outside core checkpoints.

In fresh 16–32-seat worlds the wall, pit, spawn band, food density and
spawn-to-pit travel (about 4.9–8.8 s at normal speed) are unchanged. After a
large population leaves, the arena shrinks gradually.

When the growing pit passes over a snake that hasn't entered it, the snake can
still leave. Crossing the edge inward, or starting inside, commits it to the
one-way rule as before.

The pit tests the head center's swept path each tick: after entering distance
`< r`, reaching `r` kills with reason `pit` and no credited killer, including
entry and exit within one tick. Pit-entry state resets each life.

The floor uses the least mass on the protocol-19 fam grid displaying the chosen
score (400 gives 26 segments and fam ≈ 0.1589). Boosting and the kiosk penalty
spend only mass above it. A partial final boost pellet reflects actual mass
spent; at the floor, boost is free without pellets, preventing cost-free food
generation.

`foodOnlyInsidePit: true` replaces the former above-floor death mapping with
the ordinary full-body death-food budget, including a 400-point snake. Each
candidate is scattered and quantized normally, then retained only at distance
strictly less than the live pit radius (and wall radius). A body straddling the
edge therefore drops only its inside portion; outside pellets are discarded,
never moved inward. Existing death-food admission caps still apply, so a crowded
cell can reject otherwise valid candidates.

Ambient placement uses the pit as its arena, retaining the inherited radial
profile and 20-unit generation margin. Its target is the existing live-area
target times `(pit / wall)²`, rounded down; refill earns the same fraction of
the previous rate. Every origin counts toward the target, which pauses ambient
refill but does not cap death/boost food. When the wall or pit moves, pellets
left on or outside its new edge are removed without a pickup or replacement.

Boost pellets use the same final-position filter. Boost mass spent above the
floor outside the pit is lost; it is not refunded or moved inside. This is a
balance choice the owner can revisit. Floor boost remains free with no pellets.
The decorative edge ring remains presentation-only; it is not physical food.
Setting `foodOnlyInsidePit: false` restores the previous food rules, including
above-floor death budgets in custom floor worlds. Official and sandbox defaults
remain unchanged. These are owner-directed mode rules with synthetic regressions.
The owner approved the local play build; a short matched 32/64-seat supply check
and its limits are recorded in the
[pit-food report](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/battledome/2026-10-27-pit-food/REPORT.md).
The original three-seed ten-minute study was not run.
The [earlier food study](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/battledome/2026-10-25-food-balance/REPORT.md)
describes the prior mapping and does not validate this version's food supply.

A kill at time `t` counts while `world.time < t + killScoreSeconds`, separately
from per-life `kills` and size `score`. Worlds with `killScoreSeconds` rank
the stock leaderboard and own rank by rolling kills, descending with slot-order
ties. Living seats and dead or disconnected seats with unexpired kills are ranked;
unused seats and dead seats with zero kills are absent. A newly admitted socket
connection starts at zero and replaces the prior occupant's board entry.
Respawns by the same connection and bot lives retain recent kills. The preset
defines no deadline, winner or automatic episode reset.
A new world clears the rolling score.

The [local spawn study](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/battledome/2026-10-26-safe-spawn/REPORT.md)
records safety, waiting and load limits. Admission does not grant collision immunity
or predict later turns. The host serves waiting sockets before background bots.

In every world with `spawn.mode: "circular"`, the strict tier requires the whole newborn
body to miss living heads' straight two-second paths by 600 units. Its head also
keeps three seconds of normal travel plus contact margin from old bodies (about
627 units at the floor). Inward and tangent departure segments cover three
seconds at normal newborn speed and must clear old bodies and projected paths by
400 units. Larger contact exclusions still apply. These custom checks preserve
room to leave spawn while allowing the trailing body to use 400-unit clearance.
A request that has waited two seconds may instead use the
[fallback tier](#battledome): 300-unit head paths over one second and only the
inward departure, as described there.

These rules have synthetic offline regressions in
[`tests/battledome.rs`](https://github.com/NikitaMGrimm/slither-sim/blob/main/tests/battledome.rs),
not official-server measurements. For preset use in host files and client
requests, see [hosting](raw-server.md#presets) and
[portable simulation](client-api.md#simulation).

Kill scores appear in `serve` frames as `snakes.killScore`, in the C ABI and
Python as `snake_kill_score`, and in Rust as `Simulator::kill_score(slot)`.
Rust `Observation` omits the rolling score. Geometric frames carry pit
geometry and the floor setting in [`rules`](bot-api.md#frames); `Observation`
omits them. Portable `ClientFrame.rules` receives the same live settings through
the opt-in [SlitherSim extension](raw-server.md#slithersim-rules-extension). Portable
clients receive per-life kills and the same leaderboard number column
as the browser (rolling kills when enabled), without a distinct pit death reason.
At the base size the stock browser shows the pit edge as 749 decorative pellets:
centers 3 units outside the pit, about 15 units apart, palette 8, size byte 31
(6.2). These are design choices. Markers cannot be eaten and follow normal
sector delivery. Growth past the cached edge replaces decorations immediately.
During shrink, the ring refreshes at most twice per simulation second, after
crossing a radial food-grid cell (`300 / 256` units). The previous ring remains
for another 0.5 s while rapid-food `F` packets let replacements fade in. This
leaves an outward trail of about one second of pit motion, plus the 3-unit
offset and grid rounding; it does not move the lethal boundary. After settling,
the old ring retires and the cached edge stays within one cell. Unchanged
listings keep their handles so recipients skip redundant food diffs. The
[offline fade regression](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/battledome/2026-10-26-stock-presentation/REPORT.md)
checks growth, shrink and settled views. The minimap uses
the live wall for both snakes and pit: proportional pit growth keeps its raster
cells fixed while the stock own-player marker remains aligned. Snake cells
wholly outside the pit are hidden; cells intersecting the edge keep the outline.
Pit worlds default to a 256-cell map (280 pixels in the stock browser), and
worlds without a pit stay at 136 (160 pixels). Set `minimapSide` explicitly
to override either default. Bots get only real food, including any pellet a
marker hides in the browser. Leaderboard kill counts use exact integers within
the stock score-table range; larger displayed counts saturate at its largest
exactly representable integer. Ranks still use actual rolling kills. Own length,
physical mass, per-life kills and optional local size records keep their existing
meanings. Stock labels are unchanged.

### Prey

Speeds, `turnRate` and `nutritionFactor` must be finite and nonnegative; zero
means stationary, non-turning or non-nourishing prey. `fleeHalfWidth`, sizes
and `respawnSeconds` must be positive and finite. Speeds are world units/s,
turn rate is radians/s; `cruiseSpeed ≤ escapeSpeed ≤ sprintSpeed` and
`size ≤ maxSize`. The size range must contain a positive 0.2-grid value and
remain finite when multiplied by 5, so spawned prey can respect both bounds.
The largest catch, `size² × 0.0031535 × nutritionFactor`, added to a snake's
mass must be finite. Finite speeds can still overflow accumulated prey motion;
that tick completes without the invalid motion and ends the world with an error
([terminal errors](bot-api.md)).
Protocol speed is divided by 0.032 to obtain world units/s; turn coefficients
use an 8 ms reference. These conversion scales are separate from `world.dt`.

| Field under `prey` | Default | Meaning |
| --- | --- | --- |
| `count` | `1` | Target population; zero disables initial spawning/replenishment. |
| `cruiseSpeed` | `118.75` | Roaming speed (`3.8 / 0.032`). |
| `escapeSpeed` | `192.28125` | Flight target near a minimum-speed snake (`6.153 / 0.032`). |
| `sprintSpeed` | `343.65625` | Flight target near a full-boost snake (`10.997 / 0.032`). |
| `turnRate` | `3.625` | Maximum turning rate (`0.029 / 0.008`). |
| `fleeHalfWidth` | `320` | Threat detection square's half-width. |
| `size` | `6` | Lower spawned size. |
| `maxSize` | `9.2` | Upper spawned size. |
| `nutritionFactor` | `30` | Multiplier on ordinary food nutrition at the prey's size. |
| `respawnSeconds` | `1` | Replenishment interval while below target. Credit starts after the tick that drops below target; all due intervals are spent up to the deficit, and reaching target discards credit. |

### Food admission limits

Each object has `enabled` (default `true`), positive finite `cellSize`, and
integer `maxPerCell`; zero admits no pellet of that origin. All existing food
counts toward cell occupancy. Rejected boost emission still spends mass.

| Object | `cellSize` | `maxPerCell` |
| --- | --- | --- |
| `ambientFood` | `75` | `2` |
| `boostFood` | `75` | `9` |
| `deathFood` | `75` | `22` |

### Kiosk penalty

This historical, provisional anti-camping model has
[unverified official onset and recovery](server-rules.md#defaults).
Set `kiosk.enabled: false` to exclude it from replay. All numbers must be finite;
`floorScore` and `stationaryRadius` positive. `graceSeconds` and the three rates
may be zero; a zero rate freezes its phase.
Defaults fit a 62,000-to-8,500 change over six minutes for physical score and
120 minutes for displayed score. Recovery reuses the physical decay rate as an
approximation.

| Field under `kiosk` | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | Enable the penalty. |
| `floorScore` | `8500` | Minimum physical/displayed score during the penalty. |
| `graceSeconds` | `1200` | Time before penalizing a qualifying stationary snake. |
| `stationaryRadius` | `800` | Distance threshold from its qualifying starting point. |
| `shrinkPerSecond` | `ln(62000/8500) / 360` | Exponential physical score decay rate. |
| `scoreDecayPerSecond` | `ln(62000/8500) / 7200` | Displayed score decay rate after physical size reaches the floor. |
| `recoveryPerSecond` | `ln(62000/8500) / 360` | Physical score restoration rate after leaving the area. |

## LatencyConfig

`SimulationConfig.latency` models link and processing delay for all virtual-time
agents. Hosts use `players.latency` for added socket link delay and `bots.latency`
for bot link and processing delay; all default to zero. Socket players use their
own compute time, so their processing settings must be zero. Messages stay ordered.
Virtual-time delivery and server input application use physics ticks; the host's
socket thread releases outbound frames at due times between ticks.
`LatencyConfig::measured_route()` values suit `players.latency` for local play
that should feel like the retained home route.

| Field | Default | Meaning / limits |
| --- | --- | --- |
| `roundTripSeconds` | `[]` | Base RTT candidates, each finite and nonnegative; one selected per connection. Empty means zero. |
| `roundTripWeights` | `[]` | Empty means equal weights; otherwise one finite nonnegative weight per candidate, with a positive finite sum. |
| `roundTripSpread` | `0` | Log-normal spread around the selected RTT; finite and nonnegative. |
| `uplinkShare` | `0.5` | Fraction of RTT assigned to client-to-server travel, 0–1. |
| `variation` | Disabled | Per-message extra delay; see below. |
| `pauses` | Disabled | Per-direction delivery pauses; see below. |
| `processingSeconds` | `[0, 0]` | Ordered finite nonnegative range; connection draws a base bot processing time. |
| `processingJitterSeconds` | `0` | Uniform ± spread per decision, finite and nonnegative. |

The generator's normal draw is at most about 8.57, exponential draws at most
about 36.7 times their mean. Validation requires
`max(roundTripSeconds) × exp(8.57 × roundTripSpread) + medianSeconds ×
exp(12.1 × logSigma)` and `processingSeconds[1] + processingJitterSeconds` to be
finite. That bounds single draws, not the accumulated correlated variation, so
scheduling also returns an error if a delay or pause time stops being finite or a
pause cannot advance the clock. Measured `processingSeconds` supplied with a
decision replaces its modeled duration. Rust also provides
`LatencyConfig::fixed(rtt)`, `LatencyConfig::one_way(uplink, downlink)` (both
legs finite and nonnegative) and `LatencyConfig::measured_route()`.

### Variation and pauses

Each direction is ordered. Message delay is its base share plus
`medianSeconds × exp(logSigma × (√c·X + √(1−c)·Z))`, with `c` the
`correlatedShare`, `Z` a fresh normal draw and `X` a slow unit-variance
Ornstein–Uhlenbeck state per direction. Pauses hold all messages due within them
until their end; held frames arrive together.

| Field | Default | Meaning / limits |
| --- | --- | --- |
| `variation.medianSeconds` | `0` | Median extra delay, finite and nonnegative; zero disables variation. |
| `variation.logSigma` | `0` | Log standard deviation, finite and nonnegative. |
| `variation.correlatedShare` | `0` | Share of log variance from the slow state, 0–1. |
| `variation.correlationSeconds` | `0` | Decorrelation time of the slow state; positive when the share is. |
| `pauses.ratePerSecond` | `0` | Poisson pause starts per second and direction, at most 1000 (a processing bound; delivery cannot resolve finer pauses); zero disables pauses. |
| `pauses.meanSeconds` | `0` | Mean exponential pause length. `ratePerSecond × meanSeconds` must be at most 1: merged pauses last `(e^(rate × mean) − 1) / rate` on average, so more covers nearly all time. |

`LatencyConfig::measured_route()` is the retained home-route/collector example fitted
on one set of sessions and checked on held-out ones by the
[network path study](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/fidelity/2026-10-25-network-path/REPORT.md):

```json
{"roundTripSeconds": [0.004974],
 "variation": {"medianSeconds": 0.001901, "logSigma": 0.5066,
               "correlatedShare": 0.1771, "correlationSeconds": 1.837},
 "pauses": {"ratePerSecond": 1.646, "meanSeconds": 0.01393}}
```

Against uniform jitter, held-out KS distance improves from 0.30 to 0.04, but
p99 is overpredicted by about 30% and some correlation is missed. Base RTT assumes
within-tick replies, as the host gives; even splitting and mirrored uplink are
assumptions. Use only without a real path, for in-process bots or loopback players.
A later [remote timing study](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/fidelity/2026-10-26-vps-timing/REPORT.md)
near the server saw almost none of these pauses, so they describe the fitted home
route and collector, not the server.
No near-server latency profile is added: receipt excess does not identify
one-way propagation, uplink variation or direction coupling, and no replacement
fit has development/held-out validation. Runtime latency defaults stay zero.
Server transport checks instead use all six unfiltered near-server batches,
measured like candidates, with the LOO-selected envelope described in the
[reference audit](https://github.com/NikitaMGrimm/slither-sim/blob/main/research/fidelity/2026-10-26-server-timing-references/REPORT.md).
The fixed motion/mass/prey release rules remain models; clean scheduler witnesses
test that the decoder accepts their exceptions.

## NetworkConfig

Real WebSocket connections, without simulated latency. Only `url` is required.

| Field | Default | Meaning / limits |
| --- | --- | --- |
| `url` | Required | Explicit `ws://` or `wss://` URL, without embedded credentials. |
| `origin` | `null` | Optional WebSocket Origin header. |
| `nickname` | `"SlitherSim"` | At most 24 Latin-1 characters, as the stock client allows. |
| `skin` | `0` | Byte, 0–255. |
| `customSkin` | `[]` | At most 255 bytes. |
| `requestSessionId` | `false` | Request opaque session IDs during login. |
| `decisionIntervalSeconds` | `0.042` | Client polling/decision interval; does not set server broadcasts. Each decision reads for at least 1 ms. |
| `connectTimeoutSeconds` | `5` | Connection/handshake timeout; does not bound OS DNS resolution. |
| `idleTimeoutSeconds` | `10` | Timeout without received traffic. |
| `handshake` | `"challenge"` | Supported challenge exchange, or `"direct"` login. |
| `recordWire` | `false` | Retain application payloads and local send/receipt times. |

All three durations must be ≥ 1 ns and representable as a platform `Duration`;
unrepresentable clock deadlines fail at run time. See the
[portable API](client-api.md) for polling, processing
measurements, recording bounds and reconnection behavior.

## Limits

Bounds have three kinds, with rationale beside the owning checks.

**Real limits** are errors because something breaks beyond them:

| Bound | Reason |
| --- | --- |
| `radius` and every `radiusUpdates[].radius` ≤ `1e150` | Construction and checkpoints share the same numerical envelope, keeping squared geometry and one tick of continuation finite. Config validation names the offending field before construction. |
| Sliding `dt < 16 / 437.5 s` (≈ 36.57 ms) | A slide leaves the head one contact lead (16 × scale) behind the rim. A boosting minimum-size snake that moves that far in one tick, keeping its heading, lands on or outside the rim and dies instead of sliding. Hard boundaries kill on contact anyway and accept longer steps, up to the substep bound below. |
| `dt < 0.007 × 2⁵³` s (≈ 6.3 × 10¹³ s; smaller if `usize` is narrower) | Prey advance in 7 ms substeps and boosting snakes drop food every 0.155 s; one tick's count of each must be an exact integer that fits `usize`. This also keeps a tick of boost travel, `dt × 437.5`, finite. |
| Refill rate | Refill subtracts one attempt interval at a time while credit remains; the interval must still change the refill clock in f64, or the loop never ends. |
| Largest prey catch finite | Finite settings can still overflow `size² × 0.0031535 × nutritionFactor` and the eater's mass. Catches can still accumulate past f64; that pickup stops the world: its tick completes without the gain, the step returns an error and later steps are rejected (`serve` ends the session). |
| Largest latency draw finite | Delays are added to clocks. |
| Network durations ≥ 1 ns and representable | Socket timeouts reject zero; `Instant` arithmetic must not overflow. |
| `serve` `agents ≤ 4,294,967,295` | Frame slot indices are `u32`, and `u32::MAX` means none. |
| `serve` `decisionTicks ≤ 4,294,967,295` | Frames report the ticks a step advanced as `u32`. |
| `serve` `worlds × agents` fits `usize` | Typed steps and the C ABI index slots world-major. Memory bounds worlds otherwise. |
| `serve` frame columns | Rows, counts and offsets are `u32`. A step whose frame does not fit ends the session, since its worlds already advanced. |
| Wire `agents ≤ 65,535` | Protocol-19 snake IDs, leaderboard rank and living population are `u16`. |
| Wire prey speeds, turn rate, size | Their `u16`/`u8` packet fields; see [SimulationConfig](#simulationconfig). |
| Wire prey `count ≤ 65,536`; at most 65,536 prey live | Protocol-19 prey IDs are `u16`; each living prey keeps a unique one. A retired ID is free at once, since every connection receives its removal before any reuse in the same broadcast. |
| `customSkin` ≤ 255 bytes | Appearances give its length in one byte. |
| Explicit `minimapSide ≥ 1`, positive intervals, `decisionTicks ≥ 1` | Empty maps and zero periods have no meaning. |

Finite values, nonnegative delays, probabilities in 0–1 and ordered ranges follow
from field meanings.

Work per step scales with config and always finishes: each prey advances
`dt / 0.007` fixed substeps; ambient refill makes about
`ambientReplenishPerSecond × dt` attempts, even when the target is full, since
its clock must advance bit for bit. Neither is capped; only the operator or local
controller supplies configs, never remote players.

**Valid but unmeasured** settings load with a warning (stderr for the command
line, `warnings` in `serve` reset replies, `UserWarning` in Python):

- `dt` outside the measured 6.94–7.07 ms server loop. Contact, pickup and event
  timing may differ; prey still move in fixed 7 ms substeps.
- `dt × 437.5 ≥ 126`: snakes that outrun the incremental
  body-update window are resent in full, costing bandwidth.

Defaults such as food admission cells, kiosk rates, prey behavior, vision and
latency are provisional models; other values are accepted without implying a
measured range.

**Policies** are deliberate compatibility or resource choices, not legality:

| Policy | Value | Reason |
| --- | --- | --- |
| Nickname | 24 characters | Stock-client input; the field allows 255 bytes. |
| Victory text | 140 ASCII bytes | Stock-client input. |
| `minimapSide` | at most 512 | The stock client clamps larger sides. |
| Close reason | 123 bytes | WebSocket control payload (125) minus the close code. |
| Wire arena radius | at most 32,000 | Encoding margin. Anchors encode as `u16` around 32,550, so coordinates must stay within −32,550..32,985, and encoders reject anything outside. The 550 units left for heads and bodies near the rim are not derived; a hard-mode tick's overshoot grows with `dt`. |
| Simulated link queues | 4,096 messages per direction; 2,048 combined for remote slots | Bounded memory; the run fails when full. |
| Wire records | 32 MiB per slot or connection | Drain to continue. |
| Messages | 1 MiB | Native client message size. A host connection with more than one such message plus a 16 KiB batch unsent is closed as too slow. |
| Host input | 4 KiB per message | Far above the largest stock login. |
| Host sockets | 32 pending, 16 accepts and 32 reads per poll | Fairness; slow clients cannot starve physics. |
| Host deadlines | upgrade 5 s, login 10 s, close 1 s | Connection lifecycle. |
| Host catch-up | 8 ticks per poll, 0.25 s backlog | World time defers rather than bursts. |
| Decoder retention | 4,096 snakes, 65,536 body points (4,096 per snake), 131,072 food | A broken server cannot grow received state without bound; dense worlds can reach these first. |
| Spawn attempts | 64 draws per spawn; 4,096 cached candidates with `spawn.mode: "circular"` | An exhausted search defers the spawn even if a clear pose exists. In circular mode, the joiner waits for a later search. |
| Network read floor | 1 ms per decision | A bot behind its schedule still reads its socket. |

### Reading effective geometric rules

`Simulator::rules()` and each geometric frame expose boundary mode, optional pit
radius, minimum score, kill-score window and whether boost is free at that floor.
They describe effective validated settings after overrides. The pit radius is
live geometry in circular floor worlds; the other settings remain fixed for
the world's lifetime. Live wall radius remains separate. Raw Rust bot drivers
use `geometric_context(slot)` for these rules plus their own rolling kill score.
`Observation` omits them. Portable `ClientFrame.rules` carries the same values
once a SlitherSim host reports them to an opted-in bot client, and stays unset
until then ([rules extension](raw-server.md#slithersim-rules-extension)).
