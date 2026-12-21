# Domain semantics

`[semantics]` in `solverforge.app.toml` says what a collection's records are in
the world: where they are, when they happen, and which constraint makes one
late. Tools that draw or operate on a plan read it; SolverForge Studio draws a
model with places as a route map and a model with times as a timeline, the same
native views its stock models have. The Rust domain is not touched: no
attributes, no new types, no dependencies. Without semantics a model still
solves; tools fall back to an assignment board.

Declare semantics after the domain exists (facts, entities, variables) and the
constraints are generated, then run `solverforge check`.

## Commands

```bash
# coordinates on the record: integer microdegrees (i64 or i32, optional allowed)
solverforge generate semantics locations --place lat,lon

# the place of another record: its index (usize) or its #[planning_id]
solverforge generate semantics visits --place-via location_idx:locations

# where a list owner starts and ends its sequence (a vehicle's depot)
solverforge generate semantics vehicles \
  --start-place-via depot_idx:locations --end-place-via depot_idx:locations

# when a record happens
solverforge generate semantics visits --arrival arrival --duration service_minutes \
  --time-unit minutes
solverforge generate semantics shifts --start start --end end --time-unit datetime

# the constraint whose matches on a record mean it is late
solverforge generate semantics visits --late late_visit

solverforge destroy --yes semantics visits --role late   # one role
solverforge destroy --yes semantics visits               # the whole entry
```

Each flag given replaces that role; roles not given are kept. Every write is
validated against the parsed domain and refused, leaving the file unchanged,
when a field, collection or constraint does not exist or has the wrong type.
`destroy fact|entity` refuses while semantics still declare or reference the
collection.

## Roles

| Role | Shape | Rules |
| --- | --- | --- |
| `place` | `{ lat, lon, unit }` or `{ via, collection }` | coordinates are `i64`/`i32` with `unit = "microdegrees"`; a reference reaches coordinates in one step |
| `start_place`, `end_place` | same as `place` | only on an entity that owns a list variable |
| `time` | `{ arrival?, start?, end?, duration?, unit, epoch? }` | `arrival` or `start` required; `end` or `duration`, not both |
| `late` | constraint ID | names a generated constraint |

Time units: `seconds` and `minutes` count from `epoch` (`relative`, the plan's
own zero, by default; or `unix`) and take integer fields. `datetime`
takes `NaiveDateTime` or ISO `String` fields; its `duration` is whole seconds.

A computed time (arrival along a route) must already be a field of the record,
usually a cascading shadow variable. Semantics name existing fields; they never
compute anything.

Facts and entities derive `Eq` (entities `Hash` too), which `f32`/`f64` do not
implement, so no field of one is a float. Store coordinates in microdegrees
(degrees × 1,000,000: Bergamo is `lat = 45_698_264`, `lon = 9_677_270`) and
durations or loads in whole units.

Semantics are domain meaning only: no colours, layouts or renderer names. Unknown
keys are rejected.

## Example: deliveries

```toml
[semantics.locations.place]
lat = "lat"
lon = "lon"
unit = "microdegrees"

[semantics.visits]
late = "late_visit"

[semantics.visits.place]
via = "location_idx"
collection = "locations"

[semantics.visits.time]
arrival = "arrival"
duration = "service_minutes"
unit = "minutes"

[semantics.vehicles.start_place]
via = "depot_idx"
collection = "locations"
```

What a view needs beyond this is read from the model itself: the list variable
gives each vehicle's stops in order, `#[planning_id]` and `name` fields give
names, and constraint matches mark broken records.
