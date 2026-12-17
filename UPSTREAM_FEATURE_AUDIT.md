# SolverForge Upstream Feature Audit

Audit date: 2026-12-17

This audit compares the current `solverforge-cli` scaffold surface against the
tagged SolverForge source in `/srv/lab/dev/solverforge/solverforge`
and the crates.io release state. Generated projects now target the published
SolverForge `0.32.2` release. Registry-only generated-app validation is the
release gate; `SF_USE_LOCAL_PATCHES=1` remains reserved for explicit future
prerelease checks against sibling checkouts.

The inclusion bar is starter-safe only: a feature is worth adding to the CLI
when it helps generated projects express a current SolverForge capability
without turning the neutral scaffold into a domain-specific demo.

## Source Evidence

- Published gate: `cargo info solverforge@0.32.2` resolves the published crate
  on 2026-12-17, with Rust `1.95` and the `serde`, `console`, and
  `verbose-logging` features; `verbose-logging` is
  `[console, solverforge-console/verbose-logging]`, so the web, API, and CLI
  shells keep all three and the MCP shell enables only `serde`.
- Upstream release baseline: the workspace and inter-crate dependencies at
  `v0.32.2` (`e3482893`) target `0.32.2`. The `0.19.0`
  release made list variables the sole sequence and route model; the published
  `0.19.1` through `0.19.7` patch line carries the subsequent solver fixes.
- Upstream `0.19.7..0.22.0` release surface: `0.19.8` through `0.19.14` are
  solver and scoring fixes/perf (DLAS/late-acceptance acceptance thresholds,
  incremental scoring join bookkeeping, grouped-scalar construction scratch
  pooling, Clarke-Wright retention). `0.20.0` lands accepted-count foraging for
  grouped scalar models plus deterministic fast hashing; `0.20.1`–`0.20.2` keep
  hardening grouped-scalar search and construction bookkeeping; `0.20.3` adds
  the search-order hooks described below — the first new model surface in the
  range (model-declared guided ordering for scalar search, documented in
  `docs/extend-domain.md`); `0.20.4` fixes exact DLAS bookkeeping and replaces
  rollback-based grouped move discovery with a sparse overlay validated against
  the same view. `0.21.0` is solver/scoring performance and correctness work
  (cartesian cursor pooling, tabu identity bookkeeping, detached slot reuse,
  grouped construction seed dedupe) plus one new scoring join surface:
  `group_by` on tri, quad, and penta joins. `0.21.1`–`0.21.2` add one solver
  fix: `0.21.2` rebases interior composite edges when merging local-search
  selector subgraphs (runtime-owned; no attribute or model-contract shape
  changes in the range). `0.21.3` fixes scoring to preserve net route deltas during precedence trials (runtime-owned). `0.22.0` reworks grouped-stream scoring into one accumulator kernel with positional membership retraction, slimmer retained grouping records, and relaxed complemented-source `group_by` requirements in the macros (no model-attribute shape changes).
- Upstream `0.22.0..0.23.0` release surface (39 commits, source-carrying):
  parallel local-search evaluation. `move_thread_count = { count = N }` scores
  each step's candidates on `min(N, Rayon threads, 32)` evaluators (the main
  score director plus forked replicas) while one coordinator keeps the
  sequential acceptance order. The default `auto` stays sequential.
  Constraint sets are now built from a constructor at every solve entry so
  replicas build theirs the same way (macro-generated solves wrap the model's
  constraints function; no template change). Solve statistics are recorded once
  per phase (`SolverTelemetry.phase: Option` becomes `phases: Vec`, a breaking
  telemetry shape change). Speculative work is reported as `moves_speculative`
  on the run and on each phase and as the `DiscardedSpeculative`
  candidate-trace disposition. List-shadow writes are now scored as element
  mutations (a correctness fix for streams reading inverse/index/previous
  shadows). `Move::tabu_signature` lends a `Cow` and the bridge's
  `DynamicScore` becomes a plain three-level value; neither touches generated
  code, which declares no custom moves or bridge bindings.
- Upstream `0.23.0..0.24.0` release surface (107 commits, source-carrying,
  breaking): constraint weights and an API cleanup. Breaking changes that reach
  generated apps, and how the scaffold handles each:
  - `ConstraintAnalysis.weight` becomes `weight_multiplier` (constraints now
    scale by a bound `#[constraint_weights]` weight). The generated analysis
    DTO projects `weightMultiplier` (`u32`) instead of `weight`, a breaking
    wire change for generated-app consumers. The neutral scaffold declares no
    `#[constraint_weights]`; the CLI exposes no weights surface.
  - `SelectorTelemetry` loses its six `conflict_repair_*` fields (they could
    never be non-zero). The selector DTO drops `conflictRepair*`; the run-level
    `TelemetryDto` keeps the six counters because `SolverTelemetry` still
    carries them. `PhaseTelemetry` carries none in either release, so the phase
    DTO is unchanged.
  - `SolverManager::solve` returns `SolverEventReceiver` instead of tokio's
    `UnboundedReceiver`. The retained job store holds that receiver.
  - Closures, `fn` items, and `vec(...)` are no longer stream sources. CLI
    constraint skeletons already stream from `Plan::<collection>()`; the
    internal list template's built-in constraints now stream
    `Plan::containers()`.
  - `verbose-logging` now enables `console`. The MCP shell drops it (it had no
    effect there on `0.23.0`) so the runtime banner never reaches the stdio
    transport; it enables only `serde`.
  - An `acceptor_forager` local search without `move_selector` compiles only
    when the model yields a default selector. The neutral template's explicit
    phases failed every solve of a fresh scaffold, so it now declares no
    `[[phases]]` and uses the runtime's model-aware default pipeline.
  - Assignment-owned scalar-group targets reject any other construction
    phase that reaches them. `generate scalar-group` refuses such a
    user-authored phase instead of writing a config that cannot solve.
  - `#[planning_solution]` requires a `ParseableScore`, implemented for
    `HardSoftScore`, `HardSoftDecimalScore`, `HardMediumSoftScore`, and
    `SoftScore` only (`0.24.0` adds serde for `BendableScore`, not parsing).
    `generate score|solution` rejects `BendableScore`.
  - Solver configuration rejects unknown keys at load. Generated apps parse
    the embedded `solver.toml` on the first solve; `solverforge check` does
    not reject unknown keys, so such a typo fails the job, not the check.
  - Models without `solver_toml` stop reading `solver.toml` from the working
    directory. Both templates declare `solver_toml = "../../solver.toml"`, so
    nothing changes for generated apps.
  - API removals and renames that generated code does not use: YAML config,
    `solverforge::bridge`, the `decimal` feature, `SolverHandle`,
    `MoveArena`, `IncrementalConstraint::weight()`, the
    `IncrementalConstraintSealed` to `SingleConstraint` rename, fallible
    `SearchContext`/acceptor/forager builders, `Solvable::solve` returning a
    result, `VrpSolution::vehicle_data`, and the solverforge-solver
    crate-root-only exports.
  - Runtime-owned changes with no scaffold surface: real-time problem
    changes, `solve_with_config`, score arithmetic that panics on `i64`
    overflow, exact `HardSoftDecimalScore` parsing, rejection of
    out-of-domain selector values, and a solve failure on an unparseable
    `best_score_limit`.
- `0.19.7` remains a version-surface-only release (no source delta over
  `0.19.6`), so no CLI contract question is decided by `0.19.7` itself.
- Upstream `0.19.6` feature — entity pinning: `#[planning_pin]` on a boolean
  planning-entity field preserves that entity's input genuine scalar and list
  variables during solver-generated construction and search. A pinned list owner
  keeps its input contents and order, a pinned scalar keeps its input value, a
  pinned required scalar that starts unassigned cannot be completed and fails the
  solve, and an optional pinned scalar may stay unassigned. The macro emits both
  the pin field name and a typed predicate that calls
  `PlanningEntity::is_pinned()`, and solver phases skip pin scanning entirely for
  models that declare no pins.
- Upstream `0.19.6` fixes: pinned list owners survive construction and search,
  scalar edits to pinned entities are rejected, and pinned assignments are
  retained in exhaustive search.
- Upstream `0.19.4` assignment defaults: omitted-phase assignment-backed scalar
  groups commit the hard-first required batch with grouped `FirstFit`, defer
  bounded augmenting rematches to the following required cursor, and keep
  grouped `CheapestInsertion` for optional assignments. Explicit CLI-generated
  scalar-group phases already select `first_fit`, so this remains a
  runtime-owned improvement rather than a new scaffold policy.
- Upstream `0.19.5` fixes: cancellation now retains the complete solution, the
  `late_acceptance` and `diversified_late_acceptance` score histories are
  slice-filled at initialization, and Clarke-Wright construction completes its
  full savings pass. All three are runtime-owned bug fixes; the CLI scaffold
  contract is unchanged.
- Previous upstream releases: `solverforge/CHANGELOG.md` lists `0.17.2`
  dynamic construction primitives and required-assignment streaming, `0.17.0`
  CVRP list-domain profile support, and `0.16.0` split route/savings hooks.
- Earlier upstream release: `solverforge/CHANGELOG.md` lists `0.15.2` directed
  projected self-join scoring work.
- Earlier upstream release: `solverforge/CHANGELOG.md` lists `0.15.1`
  features for the bridge crate, dynamic runtime slots, list precedence hooks,
  fixed-owner list handling, and mandatory list construction.
- Previous upstream release: `solverforge/CHANGELOG.md` lists `0.15.0`
  features for typed shared constraint sets, shared grouped-node state,
  assignment value-pattern neighborhoods, and required scalar assignment
  construction.
- Upstream release: `solverforge/CHANGELOG.md` lists `0.14.1` and `0.14.0`
  features for shared route metric classes, owner-aware route hooks,
  complemented direct cross-join groups, and filtered join preservation.
- Earlier upstream release: `solverforge/CHANGELOG.md` lists features for
  generalized grouped collectors and a scoring fix that preserves joined filter
  source indexes.
- Upstream release: `solverforge/CHANGELOG.md` lists `0.13.0` features for
  typed model-aware search defaults, streaming-first stock search, grouped
  assignment ownership/search tuning, bounded grouped scalar and conflict repair
  streams, explicit score weight wrappers, and collector additions.
- Upstream release: `solverforge/CHANGELOG.md` lists a `0.13.0` breaking
  scoring change: constraint streams removed `penalize_with`, `reward_with`,
  and the hard/soft shortcut variants in favor of `penalize(score)`,
  `reward(score)`, and typed dynamic scoring closures.
- Upstream release: `solverforge/CHANGELOG.md` lists `0.12.1` features for
  folding the former coverage behavior into scalar assignment groups and
  unifying assignment-backed grouped scalar construction.
- Upstream release: `solverforge/CHANGELOG.md` lists `0.12.0` features for
  declarative scalar planning contracts, scalar/grouped construction and repair
  configuration, model-owned grouped scalar declarations, consecutive-run
  scoring collectors, and the cleaned public constraint stream surface.
- Upstream domain docs: `docs/extend-domain.md` documents scalar candidate,
  nearby, distance-meter, and construction-order hooks on
  `#[planning_variable]`.
- Upstream solver docs: `docs/extend-solver.md` documents capability-routed
  construction, `group_name` routing into `ScalarGroup`, canonical selector
  defaults, grouped assignment construction, grouped scalar local search, and
  scalar candidate limits.
- Upstream config docs: `crates/solverforge-config/WIREFRAME.md` documents
  `group_name`, `construction_obligation`, grouped-scalar construction limits,
  and `grouped_scalar_move_selector`.
- Upstream macro docs: `crates/solverforge-macros/WIREFRAME.md` documents
  `scalar_groups = "path"` on `#[planning_solution]` and scalar hook arguments
  on `#[planning_variable]`.
- Upstream `0.25.0..0.25.1` release surface: the nearby list change and swap
  cursors keep the nearest destinations in one bounded buffer per cursor, and
  the zero-regression gate runs both sides from equal-length paths and grades
  cache and branch behaviour on Cachegrind's simulation. No public API or
  configuration changes; generated apps pick it up through the version pin.
- Upstream `0.25.1..0.26.0` release surface: stream combinators build the
  closures they store in functions generic only over what each closure
  captures, and a replica-forking `ScoreDirector` keeps its constraint-set
  constructor as a field (`ScoreDirector::with_replicas`) instead of inside
  `ReplicaDescriptor`, which is removed. Debug-info type names stay
  proportional to the constraint set (a 30-constraint app's test build carries
  0.37 GB of debug strings instead of 2.82 GB). The stream API is unchanged and
  generated apps never name `ReplicaDescriptor`, so the scaffold needs no
  template change. Every `mod.rs` and `lib.rs` upstream now holds declarations
  only, and the zero-regression gate grades code-placement-stable counters.
- Upstream `0.26.0..0.26.1` release surface: late acceptance keeps its score
  history unless a hard or medium level of the best score changes (it had
  refilled the history on every new best, which reduced it to hill climbing),
  and scalar ruin/recreate draws its batches without an entity-sized
  permutation. No public API or configuration change; generated apps pick it
  up through the version pin, and their late-acceptance searches accept the
  worsening moves the algorithm is meant to accept.
- Upstream `0.26.1..0.27.0` release surface: the CVRP crate reads leg
  distances through a pluggable `RouteMetric` (breaking for `ProblemData` and
  `VrpSolution`), Clarke-Wright savings are bounded to nearest neighbours, and
  Clarke-Wright owner admission and the scalar swap cursor open faster.
  Generated apps use neither the CVRP crate nor its types, so the scaffold
  needs no template change.
- Upstream `0.27.0..0.28.0` release surface: constraint analysis describes
  matched entities by type name and `Debug` text without copying them, grouped
  and complemented constraints report their matches, and final telemetry
  carries `resolved_phase_plan`, the policy the solve actually ran. Generated
  apps never construct `EntityRef`; the status, snapshot, SSE and telemetry
  payloads project `resolvedPhasePlan`, `null` until the solve ends.
- Upstream `0.28.0..0.29.0` release surface: constraint matches report each
  entity's planning id. Generated analysis reports per-constraint totals and
  needs no template change.
- Upstream `0.29.0..0.30.0` release surface: cascading list shadows propagate
  across list owners, `ComplementedConstraintStream` gains a filter type
  parameter, and uni grouped complements apply the stream filter. Generated
  code names none of these types.
- Upstream `0.30.0..0.30.1` release surface: a cascading list arrival is
  retracted before its structure shadows change. No public API change.
- Upstream `0.30.1..0.31.0` release surface: list element groups move,
  construct, ruin and recreate as units (`element_group_fn`, the
  `list_group_change_move_selector` and `list_group_swap_move_selector`, and
  `max_member_distance`/`max_group_owners` on ruin and construction), and
  joint groups of cascading elements compute together (`cascading_peers`).
  Opt-in model surfaces; the neutral scaffold declares none of them.
- Upstream `0.31.0..0.31.1` release surface: scoring rescores only the
  list-shadow rows a cascading move changes, and grouped ruins recreate in one
  pass with shared trial prefixes, through a new defaulted
  `PlanningSolution::list_structure_unchanged` hook the macros generate. No
  configuration change; generated apps pick it up through the version pin.
- Upstream `0.31.1..0.31.2` release surface: the default policy changes how
  much work a solve does, with no public API or configuration change. Default
  local search collects fewer accepted moves per step (4 for list variables,
  32 for scalar groups and for scalar models with nearby or repair moves, and
  32 as the precedence forager's ceiling, down from 256), and a multi-family
  union weights families by candidate cost: list ruin and unbounded k-opt draw
  weight 1 against 4. The optional assignment pass stops at a fifth of a
  time-limited solve. A fixed fleet whose strict savings hooks reject
  Clarke-Wright merges now ends default construction with every element placed
  through a `list_completion` cheapest-insertion step, and the default
  Clarke-Wright keeps 40 savings per element when a savings neighbour hook is
  declared. The new phase-plan facts (`weighting = fixed:[...]`,
  `time_budget_seconds`, the `list_completion` stage) are plan attributes, so
  `resolvedPhasePlan` carries them through its verbatim attribute projection
  without a template change.
- Upstream `0.31.2..0.31.3` release surface: `BendableScore` implements
  `ParseableScore`, so a planning solution can carry it. `generate score` and
  `generate solution --score` accept `BendableScore<H, S>` with at least one
  level of each kind; the generated weight helpers already go through
  `Score::one_hard()` / `Score::one_soft()`.
- Upstream `0.31.3..0.31.4` release surface: moves get frozen access to the
  solution, `list_ruin_move_selector` gains `source_strategy = "contiguous"`
  with `max_source_routes`, and `SolverScope::remaining_time()` replaces the
  raw time limit. `check` and `config set` validate `solver.toml` with
  `solverforge-config` `0.32.2`, so both keys are accepted; generated code
  uses none of these.
- Upstream `0.31.4..0.31.5` release surface: required assignments are placed
  through the construction cursor, and the optional assignment pass gets its
  exact time share. The phase-plan attribute `time_budget_seconds` becomes
  `time_budget_ms`; `resolvedPhasePlan` copies attributes verbatim, so it
  reaches generated apps with no template change.
- Upstream `0.31.5..0.32.0` release surface: the scoring engine filters join
  rows before retaining them and stores each retained key once.
  `LoadBalance::loads()` now yields `(&K, i64)` entries; the `--balance`
  skeleton hands the user a `&LoadBalance` and calls neither `loads()` nor
  `load()`, so it compiles unchanged.
- Upstream `0.32.0..0.32.1` release surface: list ruin recreate tries the
  lists near the removed elements, list moves run without undo journals,
  local search skips trials that only reverse whole lists or rebuild ruined
  lists unchanged, and k-opt stops emitting one-element-segment reversals.
  `savings_feasible_shared_by_metric_class = true` is a new optional
  `#[planning_list_variable]` attribute; the CLI does not write it. Entity
  pins are read through `PlanningSolution::is_entity_pinned`, which the
  macros generate, and `EntityDescriptor::with_pin_predicate`,
  `is_pinned` and `has_pin_predicate` are removed; generated code calls none
  of them. All four shells compile against `0.32.1` with no template change.
- Upstream `0.32.2` fixes a construction loop when a row is required only
  while unassigned. A later placement cannot displace that newly assigned
  row as optional. A fresh generator reuses the previous required flags.
- Upstream `0.24.0..0.25.0` release surface (source-carrying, breaking):
  configuration semantics made literal and validated, partitioned search run by
  the framework, the `auto` parallel-evaluation policy, and construction and
  runner performance. Changes that reach generated apps, and how the scaffold
  handles each:
  - `SolverManagerError` gains `SnapshotAnalysisDisabled`, returned by
    `analyze_snapshot` when the job ran with
    `score_director.constraint_match_enabled = false` (default `true`). The
    web/API routes map it to `409 Conflict` beside `NoSnapshotAvailable`, and
    the MCP server reports it as invalid params. The neutral `solver.toml`
    declares no `[score_director]`, so generated jobs stay analyzable.
  - `move_thread_count = "auto"` (the default) now uses up to four evaluators
    and chooses sequential or parallel windows per step from measured costs;
    `{ count = 0 }` is a configuration error. The commented `solver.toml`
    block describes the new default, and `check`/`config set` reject
    `count = 0`.
  - Termination criteria all apply (the first one reached stops the solve),
    `time_limit` values are literal, and no hidden time limit is added. The
    neutral `seconds_spent_limit = 30` keeps its meaning.
  - `environment_mode` seeds every mode but `non_reproducible` with a fixed
    seed, and the assert modes check scores on committed steps. The scaffold
    sets no `environment_mode`.
  - Partitioned search is a framework phase (`SearchBuilder::partitioner`
    replaces `partitioned_phase`), and new configuration rejections
    (`group_candidate_limit` without `group_name`, scalar-only keys on list
    heuristics, zero step-counting limits, non-rising great-deluge ratios,
    simulated-annealing calibration beside `level_temperatures`, zero fixed
    union weights) fail at the first solve. Generated code uses none of these;
    the unknown-key validation row below records what `check` does not catch.
- Upstream example: `examples/minimal-shift-scheduling` demonstrates
  `scalar_groups`, `ScalarGroup::assignment`, grouped scalar construction with
  `group_name`, `construction_obligation = "assign_when_candidate_exists"`, and
  `grouped_scalar_move_selector`.
- CLI coverage today: the scaffold targets `solverforge 0.32.2`, exposes the
  `web`, `api`, `cli`, and `mcp` shells, and includes the retained
  `SolverManager` lifecycle, typed SSE, snapshots, analysis,
  pause/resume/cancel/delete, generated `solverforge.app.toml`, scalar/list
  variable generation, complete executable scalar/list metadata projection,
  countable scalar ranges, full compact telemetry (including per-phase records,
  speculative counts and the resolved phase plan), bounded candidate-detail retrieval, qualified trace
  jobs, validated opt-in parallel evaluation, and a neutral `solver.toml` that
  defers to the runtime default pipeline.
- Neutral solve gate: the neutral runtime pipeline solves the untouched
  scaffold's demo data to `COMPLETED` with `0hard/0soft`.
- Mixed execution gate: fresh runtime and browser scenarios seed a required
  scalar variable plus a list variable, start a retained solve, verify that
  every required scalar is assigned inside its range and that each list element
  index appears exactly once, and exercise cancel/terminal cleanup.
- Parallel evaluation gate: the mixed runtime scenario rebuilds its app with a
  seeded, step-bounded `solver.toml`, solves sequentially, sets
  `move_thread_count.count 4` through `solverforge config set`, rebuilds, and
  solves on a pinned `RAYON_NUM_THREADS=4` pool. The two runs must agree on the
  solution, best score, steps, evaluated/accepted/applied/forager-ignored moves,
  score calculations, and the ordered consumed candidate pulls with their
  dispositions. Speculative work must appear only in the parallel run, only in
  local search, and equal the trace's `discarded_speculative` pulls. Every MCP
  phase (task-backed solve, legacy lifecycle with pause/resume/cancel, and
  byte-level stdio purity) runs with parallel evaluation enabled and asserts
  positive speculative work.
- UI and companion release gates: the crates.io index confirms
  `solverforge-ui 0.9.1` is published; the web scaffold targets its
  framework-neutral asset release and additionally targets the published
  `solverforge-maps 2.3.3`. The MCP scaffold targets the published `rmcp 3.9.0`
  (`ProtocolVersion::LATEST` stays `2026-07-28` and `LATEST_WITH_INITIALIZE`
  stays `2025-11-25` from `3.5.0` through `3.9.0`, so both acceptance-client
  negotiation paths are unaffected).
- UI `0.9.0` to `0.9.1`: `drawRoute` forwards an optional `dashArray` to the
  Leaflet polyline. The generated web shell does not draw maps, so no template
  changes; the bundled `solverforge-ui` skill documents the option.
- Maps `2.1.5` to `2.3.3`: road graphs keep only car-legal ways, edges and
  route results carry street names, access-aware snapping keeps itinerary stops
  off one-directional fragments and closed stubs, and the unused single-metric
  Dijkstra is removed. Generated projects only declare the dependency and call
  no maps API, so the retarget changes the declared version alone.
  The UI, maps, and MCP versions are independent of the `solverforge` runtime
  target.
- MCP SDK upgrade (`rmcp 3.4.0` to `3.5.0`, through `3.4.1`): the SDK-wide
  changes are additive transport/model fixes (JSON discover fallback, duplicate
  `sep-2243` header rejection, Origin allowlist default ports, explicit null
  `structuredContent` preservation) plus macro support for const paths and
  `concat!` in tool descriptions. One runtime-visible change matters here:
  `ProtocolVersion::LATEST` moves from `2025-11-25` to `2026-07-28` and a new
  `LATEST_WITH_INITIALIZE` keeps the initialize-capable version, so a client that
  lets the server choose now negotiates the task-capable `2026-07-28` version and
  receives a task handle from `solve` instead of the immediate job summary. Both
  outcomes stay covered because the CLI's acceptance client drives an explicit
  task-capable client (`2026-07-28`) and a legacy client (`2025-11-25`) in the
  MCP pipeline. The generated MCP surface itself is unchanged: no protocol
  constant is pinned by the templates.
- MCP SDK upgrade (`rmcp 3.5.1` to `3.8.0`, through `3.6.0` and `3.7.0`): the
  SDK-wide changes are client cancellation of abandoned calls, a non-blocking
  `stdio_pipes` transport, auth scope/OIDC additions, body-free HTTP status
  errors, and transport/model fixes (bounded stdio line buffer, per-request
  tool-schema lookup, 400 for a session-less non-initialize POST, float request
  ids, conflicting result/error rejection). Two server-side changes were checked
  against the generated shell: `3.6.0` rejects server-to-client requests on
  `2026-07-28` sessions, and the generated server issues none (no sampling,
  elicitation, or roots). The generated HTTP transport is stateless
  (`NeverSessionManager`, legacy session mode off); the task-backed and legacy
  lifecycle flows over Streamable HTTP both pass against `3.8.0`. The
  templates now name `ServerConfig` instead of the `ServerInfo` alias deprecated
  since `3.4.0`, and the scaffold contract asserts the generated MCP app compiles
  without deprecated rmcp API. The CLI's acceptance client moves to `3.8.0` with
  the template target.
- MCP SDK upgrade (`rmcp 3.8.0` to `3.9.0`): the SDK adds the Skills extension
  (SEP-2640), structured protected-resource discovery errors, and transport and
  model fixes. The server-side changes were checked against the generated shell:
  discover sessions now reject server-to-client requests (the generated server
  issues none), stateful session workers honour cancellation (the generated HTTP
  transport is stateless), and tool `outputSchema` generation follows the
  serialize contract. The task-backed and legacy lifecycle flows over stdio and
  Streamable HTTP pass against `3.9.0`, and the CLI's acceptance client moves to
  `3.9.0` with the template target.
- Local checkout note: `/srv/lab/dev/solverforge/solverforge` remains the
  source gate used to inspect the current release notes and feature surface.

## Inclusion Matrix

| Upstream feature | Current CLI coverage | Starter-safe verdict | Proposed CLI/scaffold change | Required tests |
| --- | --- | --- | --- | --- |
| `scalar_groups = "path"` on `#[planning_solution]` | Implemented as an opt-in solution attribute and app-spec/UI projection surface through `solverforge generate scalar-group`. | Included, opt-in only. It is the current model-owned grouped scalar entry point, but it must not appear in the neutral default. | Keep the neutral scaffold unchanged. The command updates the planning solution attribute with `scalar_groups = "scalar_groups"` and owns a clear domain hook seam. | Unit tests for solution-attribute parsing/rewrite and rendered group declarations; scaffold coverage should remain neutral by default. |
| Assignment-backed `ScalarGroup::assignment` | Implemented as `solverforge generate scalar-group NAME --assignment Entity.field` with explicit hook flags and limits. | Included. This remains the replacement for the older coverage-group concept and is generic enough for opt-in scaffolding. | The command requires an existing nullable scalar variable target and generates only metadata/wiring plus hook stubs that panic until the user supplies domain logic. | Parser/generator tests; generated-app `cargo check` after user-owned hook bodies are present; negative tests that neutral scaffolds do not emit scalar groups. |
| Candidate-backed `ScalarGroup` | Implemented as `solverforge generate scalar-group NAME --candidates provider --target Entity.field [...]`. | Included, opt-in only. It is too domain-specific for defaults but valuable as a CLI-owned wiring surface. | The command validates existing scalar targets, wires the candidate provider path, emits an explicit provider stub for local function names, and generates grouped construction plus search config unless `--skip-solver-config` is passed. | Unit tests for target rendering and config refs; generated-app `cargo check` after provider implementation exists. |
| Grouped scalar construction through `group_name` | Implemented as generated `solver.toml` phases for assignment-backed and candidate-backed scalar groups unless `--skip-solver-config` is passed. | Included only after a scalar group exists. Do not change default `solver.toml`. | The command inserts a construction phase with `group_name`, limits, and `construction_obligation = "assign_when_candidate_exists"` for both assignment and candidate groups. | Config graph tests; generated app `solverforge check`; generated app `cargo check`; runtime smoke only if the command claims solve behavior. |
| `grouped_scalar_move_selector` | Implemented as a generated local-search move selector for scalar groups unless `--skip-solver-config` is passed. | Included only after a scalar group exists. Do not add to neutral local-search defaults. | The command inserts grouped local-search config with `group_name`, `max_moves_per_step`, optional `value_candidate_limit`, and `require_hard_improvement`. | Config generation tests and generated app `cargo check`; runtime pipeline if used in an end-to-end generated scenario. |
| `construction_obligation = "assign_when_candidate_exists"` | Implemented as part of generated assignment-backed and candidate-backed scalar-group construction phases. It is not exposed as a standalone config flag. | Include only as part of scalar-group config, not as a neutral scaffold default. | Keep this tied to `generate scalar-group`; do not add it to neutral `solver.toml` or generic `config set` presets. | TOML assertions and generated app compile checks. |
| Scalar `candidate_values` hook | Implemented in this worktree: `generate variable --kind scalar` accepts `--candidate-values`, renders it into `#[planning_variable(...)]`, parses handwritten attributes, persists it in `solverforge.app.toml`, and projects it into `static/generated/ui-model.json`. | Covered. This is a generic scalar modeling capability and remains starter-safe as metadata only. | No further scaffold change. Keep hook bodies domain-owned and keep tests proving generated apps compile when the user provides the hook. | Existing parser/generator/app-spec/scaffold tests. |
| Scalar nearby hooks and distance meters | Implemented in this worktree for `--nearby-value-candidates`, `--nearby-entity-candidates`, `--nearby-value-distance-meter`, and `--nearby-entity-distance-meter`. | Covered. Nearby selectors remain opt-in because the model must bound candidate discovery explicitly. | No further scaffold change. Do not alter `solver.toml` defaults when these flags are present. | Existing parser/projection/generation/scaffold tests; keep coverage that no nearby selector is emitted by default. |
| Scalar construction order hooks | Implemented in this worktree for `--construction-entity-order-key` and `--construction-value-order-key`. | Covered. Required by scalar-only order-sensitive construction heuristics, but metadata alone should not switch solver policy. | No further scaffold change. A future config preset can validate that required hooks exist before selecting order-sensitive construction. | Existing parser/projection/generated-attribute tests. |
| Countable scalar value ranges | Implemented as mutually exclusive `--countable-range FROM..TO`, with non-negative half-open validation, macro emission, domain parsing, app-spec/UI projection, numeric web rendering, and a fresh generated-app compile check. | Covered. This is a canonical scalar value source and does not require a synthetic fact collection. | Keep the stored macro/app-spec form as `from..to`; keep the UI projection structured as numeric `from`/`to` bounds. | Parser/validation unit tests, projection assertions, and generated-app `cargo check` against 0.24.0. |
| Sequence and route modeling | Implemented only through `--kind list --elements <collection>` and current list metadata. | Included. One list representation owns assignment and order and is the canonical sequence architecture. | Keep the public CLI, app spec, parser, generated data, UI projection, and runtime gates scalar/list-only. | List generator/parser/projection tests, mixed generated-app compile and runtime gates, and CVRP metadata generation/projection assertions (no generated CVRP app is built or solved). |
| `0.19.4` assignment-backed omitted-phase defaults | Generated projects consume the runtime compiler through the umbrella `solverforge` crate; CLI-managed scalar-group phases already use explicit grouped `first_fit`. | Covered by the runtime target upgrade. The hard-first required batch and deferred rematch policy are runtime-owned and do not require a new CLI flag or template branch. | Preserve the explicit CLI-managed phase contract and let omitted-phase projects inherit the `0.19.4` runtime defaults. | Scalar-group config assertions, registry-only generated-app compilation, and upstream required-assignment runtime tests. |
| `0.19.5` runtime fixes (cancellation retention, score-history fill, complete Clarke-Wright construction) | Generated projects consume the runtime through the umbrella `solverforge` crate; the retained cancellation and local-search paths are exercised by the scalar and mixed runtime/browser scenarios. The CVRP list profile has generator, projection, and conflict-validation coverage only; no generated CVRP app is built or solved. | Covered by the runtime target upgrade. These are runtime-owned bug fixes and require no CLI flag, template branch, or compatibility path. | Keep the generated model and config contracts unchanged and validate every shell plus scalar, list, and mixed runtime pipelines against `0.25.0`. | Registry-only scaffold checks, seeded scalar/mixed generated solves, browser lifecycle tests, and CVRP generation/projection assertions (no generated CVRP runtime solve today). |
| `0.31.2` default search effort, optional-assignment budget and fixed-fleet completion | Generated projects declare no `[[phases]]`, so the runtime's new accepted-move counts, cost-weighted family union, time-budgeted optional assignment pass and Clarke-Wright list completion apply through the version pin. `resolvedPhasePlan` projects every plan attribute verbatim, including `weighting` and `time_budget_seconds`. | Covered by the runtime target upgrade. These are runtime-owned defaults and need no CLI flag, template branch, or `solver.toml` key. | Keep the neutral `solver.toml` phase-free so new apps inherit the measured defaults. | The neutral runtime pipeline and the Playwright scenarios solve the untouched `solver.toml` through the default pipeline against `0.31.2`, the browser mixed scenario under the new list accepted count and weighted union. The scalar, mixed and MCP runtime pipelines pin explicit phases and do not exercise the new defaults. The optional-assignment time budget and fixed-fleet Clarke-Wright completion are not exercised: no generated scenario declares optional assignments under a time limit or strict savings hooks. |
| `0.32.2` required rows during grouped scalar construction | A row marked required stays required through refreshes and generator changes during construction. Local search still reevaluates the predicate. | Inherited from the runtime. | No template or config changes. | Upstream `construction_resume` tests cover displacement and two rows sharing one value; the CLI pipelines do not exercise those predicates. |
| `0.31.5`..`0.32.1` required-assignment cursor, join retention, list ruin recreate and k-opt changes | Generated projects declare no `[[phases]]` and no join filters beyond the skeletons, so these runtime changes apply through the version pin. | Covered by the runtime target upgrade; no CLI surface or template change. | None. | Generated-app compile checks for every shell; the neutral runtime pipeline and the browser mixed scenario solve the untouched scaffold `solver.toml`, and only the browser mixed scenario runs the list defaults on a real model. |
| Current construction heuristic catalog | The neutral scaffold declares no phases and inherits the runtime's model-aware construction; the internal list template keeps `list_cheapest_insertion`; `config set` stays generic. CLI-generated scalar-group phases select grouped `first_fit`. | Do not mirror every variant in scaffold defaults. | Document which upstream heuristics need opt-in model hooks; the commented example in the neutral `solver.toml` shows an explicit `first_fit` construction plus local search. | Docs/audit assertions only unless a preset command is added. |
| Immutable runtime compilation and resolved selector policy | Generated planning macros and `solver.toml` enter the canonical 0.25.0 runtime compiler; the templates do not assemble phases directly. | Covered by the runtime dependency upgrade. This is runtime-owned architecture, not a new scaffold family or compatibility path. | Keep the generated model and config contracts unchanged and validate every shell plus scalar, list, and mixed runtime pipelines against `0.25.0`. | Registry-only scaffold checks, seeded scalar/mixed generated solves, and browser lifecycle tests. |
| `0.19.6` entity pinning (`#[planning_pin]`) | Not emitted by the CLI. The neutral scaffold declares no pin field and no `generate` surface writes `#[planning_pin]`; the attribute is user-authored domain metadata. The CLI's managed-block rewrites and model-contract check leave it in place: a generated app with a hand-added `#[planning_pin] bool` field passes `solverforge check` and, once `solverforge generate data` re-renders the seed with the new field, `cargo check` against the published `0.24.0` registry (re-checked 2026-11-03). Sample data seeds that bool as `idx % 2 == 0`, so half the sample entities start pinned. | Covered by the runtime target upgrade as opt-in domain metadata. Pinning is a per-entity modeling decision, not a scaffold family or a neutral default. | No scaffold change. Keep the neutral scaffold pin-free; if pinning is ever exposed it belongs in an explicit post-scaffold modeling command, in the same class as scalar groups and conflict repairs. | Generated-app `solverforge check` and registry-only `cargo check` with a hand-added pin field. Pinned solve semantics stay runtime-owned and are not exercised by this suite. |
| Parallel local-search evaluation (`0.23.0` `move_thread_count`) | Implemented as an opt-in `solver.toml` setting: both templates carry a commented `[move_thread_count]` block that documents the Rayon and 32-evaluator caps, the per-process shared pool, and the measured `auto` default; `solverforge config set move_thread_count.count N` writes it; `check` and `config set` accept exactly the runtime's `"auto"`, `"none"`, and `{ count = N }` (N >= 1) forms, because the embedded config is parsed on the first solve where a malformed value fails the job rather than the build. | Included; the neutral scaffold sets no explicit count. On `0.25.0` the runtime default `auto` measures each step and stays sequential when parallel windows would not pay off (on the small mixed demo four fixed evaluators measured slower than one, 0.21 s against 0.11 s for 300 steps), so the neutral scaffold leaves `auto` in place rather than fixing a count. No per-solve override exists upstream (`SolverConfigOverride` carries termination only), so the setting stays app-wide and build-time. | No app-spec projection: `solver.toml` is the single owner. Generated servers do not size their own Rayon pool; `RAYON_NUM_THREADS` stays the operator's knob. | Validator unit tests against every runtime form, scaffold assertions on the commented block, and the mixed runtime fixed-work parity gate plus parallel MCP phases. |
| Per-phase telemetry and speculative evaluation (`0.23.0` `phases`, `moves_speculative`, `DiscardedSpeculative`) | Implemented: `TelemetryDto.phases` projects every started phase in execution order (replacing the single `phase` record), the run and phase DTOs carry `movesSpeculative`, and the trace DTO labels `discarded_speculative`. Selector and move breakdowns carry no speculative counter upstream and none is invented. | Included as part of the full compact telemetry contract. `phase` to `phases` is a breaking wire change for generated-app consumers; `solverforge-ui 0.9.0` reads neither key. | Keep the projection one-to-one with `SolverTelemetry`; do not derive an evaluator count the runtime does not report. | Scaffold source assertions, scalar runtime assertions that sequential telemetry reports zero speculative work, and the parity gate's per-phase speculative assertions. |
| Constraint weights and analysis multiplier (`0.24.0` `#[constraint_weights]`, `ConstraintAnalysis.weight_multiplier`) | The generated analysis DTO projects `weightMultiplier` (`u32`) in place of the removed `weight`. No `generate` surface writes `#[constraint_weights]`; the neutral scaffold declares none. | Analysis projection covered; weights stay opt-in domain metadata. `weight` to `weightMultiplier` is a breaking wire change for generated-app consumers. | No scaffold change beyond the DTO. A weights surface would be an explicit post-scaffold command. | Scaffold source assertions on the DTO; weighted scoring semantics are runtime-owned and not exercised by this suite. |
| Selector telemetry without conflict-repair counters (`0.24.0`) | The selector DTO no longer carries `conflictRepair*`; the run-level `TelemetryDto` keeps the six counters because `SolverTelemetry` does. | Covered as part of the full compact telemetry contract; dropping selector keys is a breaking wire change. | Keep the projection one-to-one with the runtime telemetry types. | Scaffold source assertions and the scalar runtime pipeline's full aggregate telemetry checks. |
| `SolverEventReceiver` from `SolverManager::solve` (`0.24.0`) | The retained job store holds the `SolverEventReceiver`. | Covered by the runtime dependency upgrade. | None. | Generated-app compile checks and the retained-lifecycle runtime, MCP, and browser pipelines. |
| MCP shell runtime features (`0.24.0` `verbose-logging` enables `console`) | The MCP shell enables only `serde`; web, API, and CLI keep `serde`, `console`, and `verbose-logging`. | Covered. `console` writes the banner to stdout, the stdio MCP channel. | None. | Scaffold dependency assertions and the MCP pipeline's byte-level stdio purity phase. |
| Planning solution score types (`ParseableScore` requirement) | `generate score|solution` accepts `HardSoftScore`, `HardSoftDecimalScore`, `HardMediumSoftScore`, `SoftScore`, and `BendableScore<H, S>` (`H`, `S` at least 1), written back as `BendableScore<H, S>`. | Covered. `0.31.3` implements `ParseableScore` for `BendableScore`; a web scaffold switched to `BendableScore<1, 2>` compiles and solves on `0.32.1`. | None. | Score validator tests and the scaffold score-rewrite tests, which `cargo check` a `HardMediumSoftScore` and a `BendableScore<1, 2>` project. |
| Scalar-group target ownership in construction (`0.24.0` runtime rejection) | `generate scalar-group` refuses a user-authored scalar construction phase that reaches an assignment-owned target (untargeted, or matching `entity_class`/`variable_name`), naming the phase path and how to scope it. | Covered by refusal; candidate groups and list heuristics are unaffected. | None. | Solver-config ordering unit tests with scoped user phases. |
| Snapshot analysis gated on `constraint_match_enabled` (`0.25.0` `SolverManagerError::SnapshotAnalysisDisabled`) | Web/API routes return `409 Conflict`; the MCP server reports invalid params. The neutral `solver.toml` declares no `[score_director]`, so analysis stays enabled by default. | Covered. | None. | Generated-app compile checks for every shell (the error match is exhaustive) and the runtime pipelines' analysis calls. |
| Unknown-key rejection in solver configuration (`0.24.0`) | Not covered: `solverforge check` and `config set` validate the settings they document but do not reject unknown `solver.toml` keys, so a typo passes `check` and fails the job at its first solve. | Gap, open. | Extend the CLI-private `solver.toml` validation to the runtime's accepted key set without linking `solverforge-config`. | Validator tests against the runtime parser's accepted and rejected keys. |
| Qualified candidate execution traces | Implemented as an opt-in config setting, complete typed diagnostic DTO, `GET /jobs/{id}/telemetry`, and additive `POST /jobs/qualified` entry point carrying all required external digests and producer attestation. Candidate pulls remain absent from ordinary SSE/status/snapshot payloads. | Included but disabled by default. This preserves the runtime's compact control plane while exposing the complete diagnostic and qualification surface. | Keep the commented `[candidate_trace]` example, positive-capacity validation, separate detail route, and qualified provenance request aligned with the runtime types. | Unit config validation, scaffold source assertions, fresh generated-app compile checks, and a runtime pipeline that proves normal and qualified retained traces. |
| Model-declared guided scalar search ordering (`0.20.3` `search_entity_order_key` / `search_value_order_key`) | Not emitted by the CLI. No `generate` surface writes the hooks; the neutral scaffold's scalar variables stay hook-free and the solver's seeded-random walk is unchanged without them. | Covered by the runtime target upgrade as opt-in domain metadata. Guided ordering is a per-variable modeling decision, not a scaffold default; the CLI's construction-order hooks (`--construction-entity-order-key`/`--construction-value-order-key`) remain construction-only and unrelated. | No scaffold change. Keep the neutral scaffold hook-free; a future opt-in flag on `generate variable --kind scalar` would mirror the nearby/construction hook pattern. | Tolerance of the hooks in generated apps is runtime-owned; matrix-covered by the registry-only compile gate, not by this suite. |
| CVRP list profile and split route/savings hooks | Implemented through `generate variable --kind list`: `--domain cvrp` plus all generic distance, route/savings, metric-class, ownership, construction-order, precedence, and solution-trait metadata. Domain parsing, app spec, and web UI projection preserve the exact values. | Included as opt-in metadata; the neutral scaffold remains domain-free. The CLI rejects profile-owned overrides alongside `--domain cvrp`. | Keep hook bodies and CVRP trait implementation domain-owned. Do not inject fake route logic or a domain-specific default model. | Generator/parser tests, app-spec/UI projection coverage, CVRP conflict validation, upstream macro tests, and generated-app checks for the neutral/list templates. |
| Canonical local-search defaults | The neutral `solver.toml` declares no `[[phases]]`, so the runtime's model-aware default pipeline runs: it completes an empty model and adapts construction and local search as scalar, scalar-group, and list variables are added. The previous explicit late-acceptance plus accepted-count phases stay as a commented example. The internal list template keeps explicit phases. | Covered. On `0.24.0` an explicit `acceptor_forager` local search without `move_selector` cannot compile for a model with no planning variables, so the explicit default made every fresh-scaffold solve fail. | Keep the neutral template phase-free; generated scalar-group phases are the only phases the CLI writes, and destroying the last group restores the default pipeline. | Scaffold assertion that the neutral `solver.toml` has no `phases`, and the neutral runtime pipeline solving the untouched scaffold to `COMPLETED`. |
| Scoring collectors and grouped/complemented stream APIs, including `consecutive_runs`, `indexed_presence`, and `collect_vec` | Implemented as opt-in advanced constraint skeleton flags while leaving scoring logic to the app. | Include as skeletons only. These APIs are important, but generated neutral constraints should not choose domain-specific collectors. | Keep the skeletons on the public stream surface with explicit panic placeholders. | Existing constraint-generation tests plus focused skeleton assertions. |
| Conflict repair providers via `conflict_repairs = "path"` | Implemented as `solverforge generate conflict-repair CONSTRAINT_ID --provider provider_fn` with optional selector config. | Included, opt-in only. It requires constraint-specific provider code and is not neutral starter behavior. | The command wires `conflict_repairs = "conflict_repairs"`, emits a provider stub for local function names, and stores the exact snake_case constraint ID in generated Rust, app metadata, and solver config. | Unit tests for rendering and config mutation; generated-app `cargo check` after provider implementation exists. |
| Retained `SolverManager` lifecycle | Already represented in templates, routes, DTOs, JS hooks, runtime tests, and E2E tests. | Already covered. | No action. Keep scaffold assertions protecting snapshots, lifecycle metadata, and pause/resume/cancel/delete semantics. | Existing scaffold, runtime, and Playwright lifecycle tests. |
| Clean public stream surface | CLI-generated constraints already use `ConstraintFactory::new().for_each(Plan::...)` and do not teach generated helper-trait imports. | Already covered. | No action beyond keeping examples/docs on public SolverForge API only. | Existing constraint-generation compile tests. |

## Recommended Follow-Up Implementation Slice

The current starter-safe 0.32.2 surface is implemented, apart from the
unknown-key `solver.toml` validation gap recorded in the matrix. The next high-value slice
is domain-specific documentation and executable examples, not more neutral
scaffold defaults.

1. Keep `solverforge new` neutral and continue treating scalar groups and
   conflict repairs as explicit post-scaffold modeling choices.
2. Add human-facing examples for list profiles, scalar groups, conflict repair,
   and qualified diagnostics only with real hook bodies and real provenance.
3. Prove any runtime behavior claims with generated apps whose hook bodies are
   real Rust, not TODO stubs.
4. Treat entity pinning the same way: the runtime owns the semantics, the neutral
   scaffold stays pin-free, and any future CLI surface must target an existing
   boolean entity field rather than inventing one.

## Implementation Status

- Release state: `solverforge 0.32.2` is published on crates.io and matches
  the upstream release tag and this generated target. The
  `0.19.8..0.32.2` line is source-carrying (grouped-scalar search/perf work,
  the `0.20.3` search-order hooks, the `0.21.0` scoring `group_by` joins, the
  `0.21.2` selector-subgraph edge rebase fix, the `0.21.3` precedence route
  delta fix, the `0.22.0` grouped-stream accumulator-kernel rework, the
  `0.23.0` parallel local-search evaluation, the `0.24.0` constraint weights
  and API cleanup, the `0.25.0` configuration audit, framework partitioned
  search and `auto` evaluation policy, the `0.25.1` bounded nearby list
  candidate buffer, the `0.26.0` compact generic type names, the `0.26.1`
  late-acceptance history fix, the `0.27.0` route metric, the `0.28.0` resolved
  phase plan and match descriptions, the `0.29.0` planning ids in matches, the
  `0.30.0` cross-owner cascading shadows, the `0.31.0` list element groups and
  joint cascading groups, the `0.31.1` list-shadow row rescoring, and the
  `0.31.2` default search effort, construction budget and fixed-fleet
  completion, the `0.31.3` parseable `BendableScore`, the `0.31.4`
  contiguous list ruin, the `0.31.5` required-assignment cursor, the `0.32.0`
  join-retention rework, and the `0.32.1` list ruin and k-opt search
  changes, followed by the `0.32.2` required-row fix). Registry-only
  validation is authoritative.
  `SF_USE_LOCAL_PATCHES=1` is only for an explicit future coordinated prerelease
  check. The audit uses the current `scalar_groups` / `ScalarGroup::assignment`
  vocabulary instead of the superseded coverage-group vocabulary from the earlier
  0.12.0 candidate surface.
- Aligned: the `0.19.4` hard-first required-assignment batching and deferred
  rematch search remain runtime-owned. The CLI continues to emit its existing
  explicit grouped `first_fit` phase when it owns scalar-group solver config;
  it does not duplicate the runtime compiler's omitted-phase policy.
- Aligned: the `0.19.5` cancellation, score-history, and Clarke-Wright
  construction fixes are runtime-owned. The retained lifecycle returns the
  terminal snapshot on cancel, local-search acceptors initialize through the
  runtime, and the CLI emits no parallel policy or post-solve repair. The
  cancellation path is exercised by the scalar and mixed scenarios; the CVRP
  list-profile construction path is not exercised by a generated app in this
  suite, so it rests on the runtime dependency and generator metadata tests.
- Aligned: the `0.19.6` pinning capability is runtime-owned. The CLI neither
  emits `#[planning_pin]` nor rewrites it away, no neutral template declares a pin
  field, and the model-contract check accepts a hand-added pin field on a
  generated app. Pinned construction, search, and the pinned-required failure
  semantics are exercised upstream, not by this suite.
- Implemented: scalar fact-collection and countable value sources plus
  `candidate_values`, nearby candidate hooks, nearby distance meters, and
  construction order keys are accepted by
  `solverforge generate variable --kind scalar`, rendered into the
  `#[planning_variable(...)]` attribute, parsed from handwritten domain files,
  persisted in `solverforge.app.toml`, and projected into
  `static/generated/ui-model.json`.
- Aligned: ordered sequence and route modeling uses list variables end to end.
  The public CLI, canonical parser, app spec, generated data, UI projection,
  checks, and runtime scenarios contain only scalar and list variable contracts.
- Implemented: list `domain`, distance meters, split route/savings hooks,
  savings metric class, fixed ownership, construction ordering, precedence
  hooks, and solution-trait metadata across CLI generation, canonical parsing,
  app-spec persistence, and web UI projection. The stock CVRP profile is
  accepted without allowing conflicting profile-owned overrides.
- Implemented: every compact `SolverTelemetry` field and nested
  phase/selector/move/applied-move breakdown is projected into generated
  status, snapshot, and SSE payloads. Bounded candidate pulls use the separate
  atomic detail accessor and typed diagnostic DTO.
- Implemented: candidate tracing is configurable through
  `candidate_trace.max_entries` with positive-capacity validation. Generated
  web/API apps expose ordinary trace detail and explicitly qualified trace jobs
  with the five immutable external SHA-256 digests required by the current
  runtime contract.
- Implemented: opt-in scalar groups through `solverforge generate scalar-group`
  for assignment-backed and candidate-backed groups, including solution
  attribute wiring, app-spec/UI metadata, local hook stubs, solver config phase
  insertion inside a single CLI-managed `solver.toml` region, and destroy
  cleanup.
- Implemented: `solver.toml` validation now treats scalar groups and conflict
  repairs as exact-ID graph references. `solverforge check` and destroy
  planning inspect construction phases, top-level selectors, neighborhoods,
  nested selector children, and partition child phases instead of scanning only
  flat top-level TOML. This is implemented inside `solverforge-cli`; no
  unpublished upstream `solverforge-config` API is required.
- Implemented: scalar-group model-contract validation is shared by
  `solverforge check` and destructive commands. Candidate-backed groups reject
  assignment-only hooks, assignment rules require sequence keys, stale
  scalar-group targets are reported, solver config group references are checked,
  and `destroy entity` / `destroy variable` reject targets that are still owned
  by scalar groups.
- Implemented: opt-in conflict repairs through
  `solverforge generate conflict-repair`, including solution attribute wiring,
  app-spec/UI metadata, local provider stubs, solver config phase insertion,
  and destroy cleanup.
- Implemented: the `mcp` shell delivers the solver as an MCP server over stdio
  and stateless Streamable HTTP with task-backed solving, and
  `solverforge connect --write <harness>` writes in-project client config for
  opencode, Claude Code, Cursor, and VS Code. The repository ships the portable
  `solverforge-modeling` and `solverforge-ui` agent skills through
  `scripts/install-skill`.
- Known limitation, accepted: the MCP HTTP transport has no authentication and
  no per-caller isolation. Every connection shares one solver and task store, so
  a non-loopback `--host` lets anyone who can reach the port start solves and
  read, cancel, or delete jobs; rmcp Host validation only rejects DNS-rebinding
  `Host` headers and is not access control. This is documented on every
  user-facing surface and left unmitigated by decision, not overlooked.
- Implemented: `solverforge config set` performs lossless non-phase TOML edits
  such as `termination.seconds_spent_limit`; ordered `phases` are edited
  manually or by future phase-specific commands, not by dotted-key mutation.
- Implemented: advanced public collector skeletons for consecutive runs,
  indexed presence, collected vectors, grouped complement, and projected
  grouped constraints.
- Hardened: advanced grouped constraint skeletons use named source helpers and
  typed scoring closures instead of unsupported post-group filters, and fresh
  generated apps now compile before users replace the TODO predicates.
- Aligned: the list scaffold's built-in soft constraints use the current
  typed dynamic `penalize(|item| Score::...)` scoring API instead of the removed
  `penalize_with` helper.
- Preserved: the CLI still does not generate real Rust hook bodies. Generated
  stubs fail fast with TODO panics until the user-owned hook functions are
  implemented. Constraint placeholders name their function and
  `src/constraints/<name>.rs` file, and a solve that reaches one ends
  `FAILED`.
- Aligned: the `--unary`, `--reward`, and `--pair` skeletons score as their
  help says: unary is `for_each` + `filter` + `penalize` for both hardness
  levels, reward is `for_each` + `filter` + `reward`, and pair filters out
  unassigned entities before a `joiner::equal` self-join (each unordered pair
  once; `0.32.2` has no `for_each_unique_pair`) and selects conflicts with a
  filter.
- Changed: the neutral `solver.toml` declares no `[[phases]]` and defers to the
  runtime's model-aware default pipeline; its explicit phases remain as a
  commented example. Its commented candidate trace block documents the opt-in
  without enabling diagnostic overhead.
  Scalar/list metadata flags do not select unrelated heuristics automatically.
- Not implemented by design: neutral scalar-group, conflict-repair, or grouped
  solver defaults. These remain opt-in modeling resources.

## Non-Goals

- Do not add `minimal-shift-scheduling` or any domain-specific demo to
  `solverforge new`.
- Do not make grouped scalar construction or `grouped_scalar_move_selector` the
  neutral default.
- Do not generate hook functions that silently return fake business logic.
  Generated local stubs must panic until the user supplies real logic.
- Do not reintroduce scaffold-family aliases, legacy variable kinds, or
  compatibility rewrites for old generated project shapes.
- Do not add scalar predecessor topology; ordered sequences and routes belong to
  list variables.

## Validation Gate For Future Code Changes

Any implementation from this audit should pass:

- focused parser/generator/app-spec tests for the new metadata;
- scaffold contract tests proving fresh generated projects include only the
  opt-in scalar-group surface requested by the user;
- generated app `cargo check` against the published `0.32.2` registry target;
- runtime pipeline coverage only if the new command claims actual solving
  behavior;
- `SF_USE_LOCAL_PATCHES=1` only for an explicit future sibling-checkout
  compatibility check, followed by the same registry-only gate once that target
  is published.
