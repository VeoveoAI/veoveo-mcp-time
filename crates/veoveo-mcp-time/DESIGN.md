# Time MCP Design

This document is the design and operational contract for the `veoveo-mcp-time`
crate.

Time gives agents one temporal authority for civil time, military date-time groups,
GNSS time, epochs, operational calendars, clock quality, and events. Every resolved instant carries the authority releases and
uncertainty used to interpret it. Map and Optimization can therefore consume time
without reconstructing timezone or leap-second assumptions.

## Service Identity

```text
crate        veoveo-mcp-time
binary       veoveo-mcp-time
repository   veoveo-mcp-time
slug         time
URI scheme   time
permissions  time.*
MCP          /time/mcp
liveness     /livez
readiness    /readyz (ready while the clock is observed)
port         8800
```

## Standards And Protocols

| Standard or protocol | Implemented profile |
|---|---|
| [Model Context Protocol](https://modelcontextprotocol.io/specification/) | Version `2026-07-28`, JSON-RPC 2.0 over Streamable HTTP, under the [hosted MCP contract](https://github.com/VeoveoAI/veoveo-hub-sdk/blob/a1d9d653ae3d723821cdeeab92f4a67acdca39ce/crates/veoveo-hub-sdk/DESIGN.md) `https://veoveo.ai/contracts/hosted-mcp`. The server exposes tools, resources and templates, prompts, completions, subscriptions, notifications, typed structured content and skills. |
| [MCP Skills extension](https://github.com/modelcontextprotocol/ext-skills) `io.modelcontextprotocol/skills`, SEP-2640, and the [Agent Skills](https://agentskills.io/specification) format | The skills under `skills/`, embedded at build time and served at `skill://time/{name}/{path}` through the SDK; see [Skills](#skills) |
| [JSON Schema Draft 2020-12](https://json-schema.org/draft/2020-12/) | Temporal expressions, authority bindings, calendars, epochs, windows, clock evidence, tasks, and results. |
| [I-JSON RFC 7493](https://www.rfc-editor.org/rfc/rfc7493.html) | Every JSON integer Time admits or emits lies within -(2^53 - 1) through 2^53 - 1, which a JavaScript number holds exactly; wider quantities are a `NanosecondBound` or a `TimeSpan` (see [JSON Numbers](#json-numbers)). |
| [Veoveo concrete resource components](https://github.com/VeoveoAI/veoveo-core/blob/9a6b3ff95469ff19f9ccb513421a57ba6751aa9e/platform/types/DESIGN.md#concrete-resource-components) | All resource addresses use the shared URL 2.5.8 and percent-encoding 2.3.2 profile with Time's route, ID, and cursor validation. |
| [URI Template RFC 6570](https://www.rfc-editor.org/rfc/rfc6570) | Discovery declares simple ID variables and reserved expansion for slash-separated zone keys. Collection pages continue through a `cursor` query parameter on the collection root. The server parses concrete addresses through its typed resource contract. |
| MCP Tasks extension `io.modelcontextprotocol/tasks` | Version `2026-07-28`; schedule expansion and timeline validation use durable, resumable task operations. |
| MCP Apps SEP-1865 `ext-apps` | Version `2026-01-26` under the SDK's [MCP Apps contract](https://github.com/VeoveoAI/veoveo-hub-sdk/blob/154a473/crates/veoveo-hub-sdk/src/apps/DESIGN.md): one self-contained view, `ui://time/now`, with its linked tools, host context and `inline` and `fullscreen` display modes. The host forwards MCP's own `subscriptions/listen` and Tasks methods, so the view's wakes are Time's `notifications/resources/updated`; nothing is added to the `ui/` namespace. |
| [Veoveo server registration](https://github.com/VeoveoAI/veoveo-hub-sdk/blob/a1d9d653ae3d723821cdeeab92f4a67acdca39ce/crates/veoveo-hub-sdk/src/registration/DESIGN.md) | Time initially registers through RFC 7591 and resumes native saved RFC 7592 credentials across process restarts; explicit retirement deletes registration. It discovers the registration endpoint from RFC 8414 metadata and advertises `ai.veoveo/registration` and `ai.veoveo/authorization` in MCP Discover. |
| [JWT access tokens RFC 9068](https://www.rfc-editor.org/rfc/rfc9068.html) | The Hub forwards each admitted request with an ML-DSA-87-signed access token whose RFC 9396 `authorization_details` carry the caller's granted Time permissions. Time verifies the token against the issuer and keys its registration returned. When a token names a key Time does not hold, Time reads the issuer's RFC 8414 metadata and fetches its `jwks_uri` with the registration's HTTP client, at most once per refresh interval. |
| [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339.html) | UTC and numeric-offset timestamp input and canonical UTC output, including explicit leap-second handling. |
| [RFC 9557](https://www.rfc-editor.org/rfc/rfc9557.html) | Timestamp input with an IANA time-zone annotation and explicit ambiguity policy. |
| IANA Time Zone Database and [TZif RFC 8536](https://www.rfc-editor.org/rfc/rfc8536.html) | Versioned civil-time authority, compiled release products, zone completion, and fold/gap resolution. |
| IANA `leap-seconds.list` | Versioned TAI-UTC transition authority. Every canonical instant binds its TZDB and leap-second releases. |
| SHA-256 digests | Requests, stored metadata and provenance use the foundational `Sha256Digest` spelling, `sha256:` followed by 64 lowercase hexadecimal digits. |
| TAI, UTC, TT, TDB, GPS, and Galileo system time | Typed projections from one integral TAI instant. The server records authority and uncertainty rather than treating scales as interchangeable strings. |
| [NTPv4 RFC 5905](https://www.rfc-editor.org/rfc/rfc5905.html) and [Network Time Security RFC 8915](https://www.rfc-editor.org/rfc/rfc8915.html) | Approved node clocks may use NTP/NTS. Time MCP consumes a bounded `ntpd-rs` observation; it does not act as an NTP network endpoint. |
| HTTPS | Every connection follows the SDK's [TLS profile](https://github.com/VeoveoAI/veoveo-hub-sdk/blob/main/crates/veoveo-hub-sdk/DESIGN.md#tls-profile), which the binary installs first at startup: TLS 1.3, `TLS_AES_256_GCM_SHA384`, `MLKEM1024`, then `X25519MLKEM768`, then `secp384r1`. Registered IANA authority sources are acquired under fixed host, media, digest, size, and elapsed-time policy. |
| [PostgreSQL 19](https://www.postgresql.org/docs/19/) | Server 19.0 through [sqlx](https://docs.rs/sqlx/0.9.1) 0.9.1 on AWS-LC, as the [installation database design](https://github.com/VeoveoAI/veoveo-core/blob/9a6b3ff95469ff19f9ccb513421a57ba6751aa9e/docs/DATABASE.md) describes. Time owns the schema `time`, applies its own migrations from `migrations/` and runs every statement from a `.sql` file that sqlx checks against the migrated schema. Its statements and schema follow that design's server schema rules, which a native conformance test checks. Row triggers publish changes on the `time` channel through `LISTEN`/`NOTIFY`; activation serializes on a transaction advisory lock and `SELECT … FOR UPDATE`. pgvector 0.8.7 in the installation's `_extensions` schema holds the knowledge vectors. |
| [Veoveo knowledge contract](https://github.com/VeoveoAI/veoveo-hub-sdk) `ai.veoveo/knowledge` | `search_knowledge` over `time.events` through the SDK's ready-made PostgreSQL search, embedded through Embedding's `embed` tool with the client of `veoveo-mcp-embedding`; see [Knowledge](#knowledge) |

Time JSON uses camelCase members and snake_case vocabulary; decoding rejects
retired and mixed keys. Authority source is a closed tagged object: bootstrap
has no payload members, while acquisition carries its typed source and acquisition IDs.
The source variant order and admitted JSON spellings stay fixed. SQL, CLI/environment, prompt arguments, IDs and URI queries
keep their profiles. `ntpd-rs` retains upstream snake_case fields and PascalCase
leap values. Event cursors use envelope version 2 with `taiSeconds`/`eventKey`;
calendar, epoch and authority positions use envelope version 1.
Bootstrap identity and source digests hash raw TZDB/leap bytes, excluding JSON.

## Domain Contract

Time answers four operational questions:

- What physical instant does an expression identify under the active authority?
- How does that instant project into another zone or time scale?
- Which intervals and precedence constraints apply to an operation?
- Is the host clock good enough for the requested policy?

The canonical instant is `TimeInstant`:

```text
tai_seconds_since_1970
nanosecond
uncertainty               bounded nanoseconds, or unbounded
authority.tzdb_release_id
authority.leap_seconds_release_id
```

Integral TAI seconds make ordering and interval arithmetic independent of civil
clock changes. Nanoseconds retain subsecond coordinates. The uncertainty is carried
forward as evidence rather than folded into the timestamp; it is unbounded when its
source states no finite bound, as an unmeasured clock does. Authority ids bind every
instant to one TZDB release and one leap-second release.

`TimeWindow` is a nonempty half-open interval `[start, end)`. Its constructor and
JSON decoder require increasing nominal coordinates and one authority pair for both
bounds. Read-only accessors preserve those relationships after construction. This
convention makes adjacent shifts,
reservations, and routing windows compose without double-counting their shared
boundary.

## JSON Numbers

Every integer Time admits or emits in JSON lies in the I-JSON (RFC 7493) exact range,
-(2^53 - 1) through 2^53 - 1, which a JavaScript number holds exactly, so an App or any
other JSON client reads Time's values and sends them back unchanged. Quantities that
need more range are split or carry an explicit state:

| Value | Representation |
|---|---|
| an instant's uncertainty, a resolution's additional uncertainty, a clock's error bound | `NanosecondBound`: `{"kind":"bounded","nanoseconds":n}` with `n` in `0..=2^53 - 1`, or `{"kind":"unbounded"}` when no finite bound is stated |
| an epoch-relative offset, a timeline's minimum and maximum separation | `TimeSpan`: `{"seconds":s,"nanosecond":n}` with `s` in the range and `n` in `0..=999999999`, split by Euclidean division as instants are; a separation is not negative |
| an instant's TAI seconds, Unix and TAI expression seconds, a projection's Unix seconds | an integer in the range, about 285 million years either side of 1970 |
| `TimeVersion`, `TimeWriteGuard` | `1..=2^53 - 1` and `0..=2^53 - 1` |
| a clock policy's maximum error in nanoseconds and maximum holdover in seconds | `1..=2^53 - 1` |
| a clock's estimated offset in nanoseconds and holdover age in seconds | an integer in the range |

Every other integer is 32 bits or narrower. GPS seconds of week, Julian days and scale
seconds are IEEE doubles, which JSON parsers already read as such. Decoding refuses an
integer outside its range, the schemas declare each range, and the engine refuses to
produce an instant, projection or span outside it. Adding bounded uncertainties beyond
`2^53 - 1` nanoseconds, about 104 days, fails; adding an unbounded one gives an
unbounded uncertainty. `NanosecondBound` orders every bounded value below unbounded, so
window algebra keeps the larger of two uncertainties as before.

## Portable Value Admission

Expression, projection, calendar, timeline, source and release construction and
JSON decoding share portable checks. GPS seconds are finite in [0,604800), Julian
and scale values are finite, and optional GPS week/seconds occur together. Local
calendar syntax, positive recurrence counts and intervals, point-name references
and separation bounds are checked without resolving a loaded authority. Expression
zone names keep their 128-byte profile; resource zone names keep their distinct
1024-byte profile. Fold, gap, leap and active-zone interpretation stay in the engine.

Source metadata shares its existing bounded printable fields and HTTPS profile
without credentials or fragments. Release paths use the existing absolute-path
profile and validation cannot precede retrieval. These checks confer no network or
file authority. Clock assessments agree with their violations; observation syntax
is portable while freshness, node trust and quorum are evaluated by the clock service.

Acquisition progress has a mutable representation. Its status, phase, staged-release
presence and creation/update order are checked on decoding, before catalog writes
and after selected lifecycle columns are applied. Queued work has no staged release;
running download/validation and cancellation retain their documented phases; only
successful completion claims a staged release. Failure and cancellation preserve
uncertain external outcomes according to the acquisition service. Current source
ownership and selected release existence are checked at use time.

Administration tools report a missing record, a version conflict or an invalid value
as a tool execution error in the result, as MCP specifies, and anything else as an
internal error.

## Architecture

### Library Features

The server library owns the public `contract` module. Consumers select
`default-features = false, features = ["contract"]` to reuse temporal IDs, DTOs,
authority references, the `TimePermission` vocabulary and the `TimeScope` enum. This
feature depends on `veoveo-types`, the registration declarations, Serde, Schemars, and
Chrono's date/time representation with clock support disabled. It includes no MCP transport, asynchronous runtime, database
client, acquisition engine, or provider dependency.

`runtime` adds the temporal engine, catalog, acquisition service, clock observation,
and application state. `mcp` adds the HTTP and MCP adapters and enables `runtime`.
The default feature is `mcp`; the binary requires it. Native catalog tests require
`runtime`. Contract consumer tests require only `contract`. The runtime still uses
shared task and identity contracts; only the contract feature promises dependency
isolation from those components.

All source, release, acquisition and event metadata carry `TimeVersion`, as do
immutable calendar and epoch versions. The type admits `1..=2^53 - 1`, preserves the
numeric JSON representation and checks advancement for exhaustion. Source creation
uses `NewTimeSource` with the zero-only `SourceCreationVersion`; it cannot substitute
for persisted `TimeSource` metadata. `CreateSourceRequest` keeps its existing nested
fields and required numeric zero. Catalog creation publishes version one. Mutation
guards and metadata keep their types through catalog calls and event settlement.

`SubsecondNanoseconds` admits `0..=999999999` in instants, Unix/TAI expressions,
event cursors and persistence drafts. It serializes as the existing numeric field;
omitted expression fractions default to zero. Uncertainty is a `NanosecondBound`, and
offsets and separations are `TimeSpan`s, each with its own range (see
[JSON Numbers](#json-numbers)). `TimeInstant::from_total_nanoseconds` and
`TimeSpan::from_total_nanoseconds` split negative coordinates with Euclidean division
and reject a seconds value outside the JSON range. Epoch-relative resolution uses those
constructors. Fractional numeric conversion
checks the floating-point upper endpoint and rounding carry before adding its epoch.
Protocol-library calls and database driver records receive raw integers at their adapters.
Leap-table NTP conversion checks epoch subtraction. TAI-to-UTC conversion selects the
offset directly from the ordered TAI transition intervals and checks the final subtraction;
it preserves representable early coordinates without guessing an offset from the newest entry.

`TimeAuthorityReference::new` takes a typed release URI, dataset kind, provenance,
digest and nonblank version label. The URI supplies the release ID. A private wire
adapter preserves the published fields and checks their repeated identity on decoding.
`EffectiveTimeAuthority::new` checks the two dataset roles and distinct release IDs;
its `binding` method derives the instant's `AuthorityBinding`. Both the binding and
the complete pair expose read-only accessors. `AuthorityContext` derives its private
binding from the checked pair and exposes read-only accessors for its metadata and loaded
time databases. Catalog reads select visible records in SQL and verify their
producing-acquisition relationships.

The schemas constrain each pair member's dataset kind and require a nonempty version
label. Decoding additionally checks URI/ID equality, distinct release IDs and nonblank
labels; those relational and whitespace checks use the Rust constructors. These metadata
checks describe reference consistency; authority selection and file loading run in the registry.

`ResolveTimeOutput::new` takes an instant, its complete authority pair and the engine's
`TimeProjection`. Construction and JSON decoding require the instant's binding to agree
with both release references. Read-only accessors protect the admitted pair. Projections
keep their existing flat wire fields; the schema describes that shape, while the constructor
checks release agreement. The contract library does not load authority files or recompute
UTC, GPS and Julian representations. The temporal engine owns those calculations.
`ConvertTimeOutput` embeds this checked resolution as its `canonical` field.

`TimeWindow` keeps the existing `start` and `end` wire fields. Its schema describes
each instant; the Rust constructor enforces ordering and authority agreement across
the fields. Runtime operations also check that this pair matches the active engine.
Interval uncertainty describes the selected nominal bounds and does not widen them.
The contract's intersection method clips two checked windows and returns no window
for disjoint or touching inputs. Equal endpoint coordinates keep the larger uncertainty.

A claimed Task whose persisted request no longer decodes settles as failed.

`TimePermission` declares Time's five permission names once through `Vocabulary` and
implements `PermissionDefinition` with each permission's resource, access and risk.
`TimeScope` declares the single coarse OAuth scope `time`.
[Authorization](#authorization) describes how handlers use them.

`mcp/setup.rs` binds Time's provider, scope and typed `Routes` through
`McpServerContract`. Ready routes associate each tool request and resource reader
with its output, policy and cache selection. Setup derives descriptors, registration
authorization and discovery from that table. The host supplies documentation routes.

`TimeResource` contains only owner path and filter data and implements
`ResourceAddress`. Its shared route declarations own typed IDs, versions and the
reserved zone tail. Resource collection readers use `ReadCollection`, which owns
limit/cursor URI encoding and admission; discovery and authorization derive the
same optional `{?limit,cursor}` expression from the owner root template. Unsupported
parameters, fragments, encoded ID aliases, relative paths and incorrect ID families
are refused before dispatch. `TimeAuthorityReleaseUri` restricts provenance fields
to acquired or packaged authority references, and its builder checks source agreement.

`TimeVersion` validates the positive JSON integer range. `TimeZoneId` validates a
relative TZDB key with nonempty ASCII name components and a maximum of 1024 bytes;
the active authority determines whether that zone exists. It preserves slash-separated
names and literal plus signs in the public resource path.

Collection families and typed seek keys live in `contract/collections.rs`. The
canonical Core `Pager` admits a bounded family-branded wire token against current
context, supplies the SQL seek and lookahead bound and constructs the immutable
`Page`. Deserialization alone admits only observable wire bounds; it grants no
context or authority. There is no Time cursor codec or unchecked page DTO.

Temporal IDs validate their domain prefix, length, and character set during JSON
deserialization as well as construction. `TimeAccessContext` carries tenant and
principal selection for database access; it is distinct from an authorization scope.

### Hosted Process

```text
agent
  |
  | MCP and Task API
  v
Hub
  |
  | RFC 9068 access token with granted Time permissions
  v
veoveo-mcp-time
  |-- temporal engine
  |-- MCP resources, tools, prompts, completions, and subscriptions
  |-- durable task adapter
  |-- IANA acquisition and zic compilation
  |-- ntpd-rs observation adapter
  |-- PostgreSQL schema `time`, change listener and due loop
  `-- persistent authority release volume
```

The Rust process owns the HTTP server, acquisition jobs, active authority cache, the
change listener, the event due loop and Task API workers, which also run the index Tasks
of the knowledge search. The same image contains
`zic`, the bootstrap TZif database, and the bootstrap IANA leap-second file supplied by
Debian `tzdata`.

## Authority Data

Time uses two independently versioned authority families.

| Family | Authoritative content | Runtime product |
|---|---|---|
| `tzdb` | IANA Time Zone Database source release | compiled TZif directory |
| `leapSeconds` | IANA `leap-seconds.list` | validated TAI-UTC transition table |

An installation begins with the TZif and leap files in the image. Their bootstrap
release IDs bind the authority family and SHA-256 digest of the packaged source file.
`server/bootstrap.rs` constructs their references through the typed URI builder.
The same bytes keep their identity across restarts and file relocation; changed bytes
receive a different identity. Tenant administrators can register
HTTPS sources, acquire new content, inspect staged releases, and activate one
release per family.

An `AuthorityBinding` selects the active pair. Activating one family preserves the
current release of the other family. The engine reloads the pair as one context,
which keeps civil and physical projections coherent.

Every effective family also carries a compiler-ready `TimeAuthorityReference`.
The reference names its immutable acquired-release or packaged-bootstrap URI,
release id, dataset kind, version label, and canonical SHA-256 digest. Acquired
releases name the registered source and producing acquisition. Image-provided
authorities use the explicit `bootstrap` source kind and a digest of the packaged
source file. Consumers can therefore admit a result from its returned references
without searching the authority catalog.

Release and acquisition metadata, acquisition requests and persistence drafts carry
digests as the foundational `Sha256Digest`, whose one spelling is `sha256:` followed
by 64 lowercase hexadecimal digits. Only driver records hold digest strings. Download
verification, acquisition idempotency and provenance compare that one spelling, and
diagnostics do not quote a rejected digest. Catalog reads check each release digest
and each present acquisition digest even when the JSON body matches the indexed value.

### Acquisition Flow

The administrative acquisition job runs inside the Time process:

1. Resolve the enabled registered source under the authenticated tenant.
2. Download over HTTPS with redirects disabled, a response deadline, a media-type
   check, and a byte limit.
3. Compute SHA-256 while streaming to the private acquisition workspace.
4. Compare an optional expected digest before interpreting the content.
5. Validate leap data or safely extract and compile a TZDB source archive with
   `zic`.
6. Load representative TZif records or parse the leap table.
7. Move the product into an immutable release directory and create a staged
   release record.

Archive extraction accepts regular files and directories. Absolute paths, parent
traversal, device entries, links, and expanded content beyond the configured limit
are excluded from the product.

Acquisition idempotency is scoped to tenant, principal, and idempotency key. A
repeated request returns its existing job when source and expected digest match.
Cancellation produces the terminal `cancelled` state and removes scratch content.

### Activation

Activation uses two checks before publication:

- optimistic versions for the staged release and active family pointer;
- a full load of the prospective TZDB and leap-second pair.

One PostgreSQL transaction marks the candidate active, advances the family pointer
and retires the superseded release. The candidate update requires its tenant, key,
family, staged state and expected version. Pointer replacement rechecks its tenant,
family, current release, previous-release history and version. Retirement requires
the previous release's tenant, family, key, active state and observed version below
the storage maximum. A statement that matches no row rolls back the candidate, pointer
and retirement together and reports a typed `ActivationConflict` naming the failed
check. The process then replaces the tenant engine; the pointer's row trigger notifies
subscribers of `time://authorities/current` on every replica.

Authority release records retain source id, source URL, SHA-256 digest, retrieval
time, validation time, version label, artifact path, lifecycle state, and optimistic
record version.

`catalog/activation.rs` prepares a private draft containing the staged candidate
and the complete admitted pointer/release snapshot. The registry loads the prospective
pair from that draft under its 30-second deadline, then consumes the draft to publish.
The public runtime activation method always performs file preflight.
The commit compares both families and the candidate with their observed metadata;
an absent pointer is part of that comparison. Changed metadata rejects publication
even when an external repair did not advance the version.

The transaction first takes a transaction advisory lock keyed by the tenant, so the
activations of one tenant run one at a time. Row locks cannot cover a pointer that
does not exist yet, and the advisory lock does. The transaction then locks the
tenant's pointers and the candidate and preflight releases with `SELECT … FOR UPDATE`
in key order, rereads the pointer/release snapshot and the candidate, and compares
them with the preflight observation before changing a row. A writer that repairs a
locked row waits until the activation ends. Clients load the current pair again
before retrying; the server performs no automatic mutation retry.

The schema holds the relationships that need no transaction. A pointer references a
release of its own tenant and family through a composite foreign key, as does its
previous release. Its history agrees with its version: version one has no previous
release, and a later version names one other than its current release. Releases and
acquisitions reference their tenant's source, and an acquisition's staged release must
exist. Native qualification covers different-family contention starting with absent
pointers, existing pairs, the locks held against concurrent repairs, stale preflight
metadata, relationship changes inside the transaction, tenant mismatch and failed file
loads.

### Tenant Authority Contexts

Every engine request reads the active tenant pair and resolves each selected release's
acquisition provenance. The pointers and their releases come from one repeatable-read
snapshot, followed by at most two provenance reads; authority-only requests do not
load epochs. A family without a stored pointer uses its packaged bootstrap reference.
Invalid visible metadata and database errors fail the request.

The registry caches loaded contexts under the Store's typed tenant identity. A hit
requires the current effective references, provenance and artifact paths to match
the cached inputs. An engine gets its own epoch map while sharing the loaded
authority data. A change notification for a tenant's release, acquisition or pointer
evicts that tenant's context, and a listener reconnect evicts every context; a
generation token prevents an earlier loader from repopulating an evicted cache.
Request-time catalog checks also cover delayed or disconnected notification delivery.

Selection and file loading share a 30-second deadline. TZDB loading runs on a blocking
worker, and async leap-file reads preserve the runtime's responsiveness. A failed load
or explicit reload removes the tenant's cached context. Exact authority-release
metadata reads use the packaged reference or the tenant-scoped release catalog and
can support diagnosis when the current engine cannot load.

## Accepted Time Expressions

`resolve_time` accepts a tagged `TimeExpression`.

| Format | Contract |
|---|---|
| `rfc3339` | UTC or fixed-offset timestamp |
| `rfc9557` | timestamp with an IANA zone annotation and explicit disambiguation |
| `civil` | local date-time, IANA zone, TZDB release id, and fold/gap policy |
| `unix` | seconds and nanoseconds since the Unix epoch |
| `tai` | TAI seconds and nanoseconds since 1970-01-01 TAI |
| `gps` | GPS week and seconds of week |
| `julian_tai` | Julian day in the TAI scale |
| `militaryDtg` | `DDHHMMZMONYY` or `DDHHMMSSZMONYY` with a NATO zone letter |
| `epoch_relative` | epoch id and signed `TimeSpan` offset |

Civil folds and gaps default to `reject`. Callers select `earlier` or `later` when
the operation has an explicit policy. Military zone `J` requires an IANA zone and
is rejected by the DTG parser because `J` denotes local time rather than a fixed
offset.

Resolution returns the canonical instant together with UTC RFC 3339, an explicit
`utcIsLeapSecond` flag, military DTG, Unix seconds, GPS week/seconds when the
instant follows the GPS epoch, and Julian TAI day. A positive leap second keeps its
`:60` representation instead of collapsing onto an adjacent UTC second. Resolution
and conversion return the two effective authority references. They do not attach a
current clock observation because supplied-instant conversion is deterministic.

`convert_time` validates the instant's authority binding before projecting it. It
can return selected IANA zoned values and UTC, TAI, TT, TDB, GPST, and GST scale
representations.

## Operational Calendars

An `OperationalCalendar` is immutable by `(calendar_id, version)`. It declares one
IANA zone, local windows, daily or weekly recurrence, optional weekday filters,
count or until bounds, excluded civil dates, and caller-defined labels. The version
is its own idempotency: `create_calendar` with a version that exists answers the
stored version when the content is the same and conflicts otherwise, so a caller
retries a publication without a separate key. An epoch version behaves the same.

`expand_schedule` resolves the local windows through the active TZDB and clips them
to an authority-bound horizon. The output is ordered, numbered, and bounded by
`maximumOccurrences`. Expansion understands offset changes because every occurrence
is resolved from its local civil time rather than by adding fixed UTC durations.
Clipped bounds retain the selected horizon endpoint's uncertainty. A bound shared with
an occurrence keeps the larger uncertainty, and an occurrence touching only the
horizon's exclusive edge is omitted. Recurrence count and cutoff apply to the original
occurrences before clipping; labels carry through to the numbered results.

The operation accepts at most 1,000,000 returned occurrences and uses a bounded
calendar search horizon. Invalid local times remain explicit errors unless the
calendar chooses a supported unambiguous time.

## Epochs And Timelines

An epoch gives a named physical instant a version. Agents can then resolve
expressions such as an offset from launch, H-hour, or the start of a convoy window.
Each calculation forks the tenant's authority engine and loads only the epoch ids
named by its input expressions. One `DISTINCT ON` query selects the latest version of
each key inside the caller's tenant, in batches of at most 100 keys. The request has a
30-second epoch-read deadline and accepts at most 100,000 expressions. A calculation's
epoch set belongs to that calculation, so concurrent requests cannot replace it.
Engine maps keep `EpochId` keys. Relative resolution requires the epoch's
authority pair to match the active engine and preserves its uncertainty while adding
the requested offset. Additional resolution uncertainty uses checked addition; a sum
of bounded uncertainties beyond `2^53 - 1` nanoseconds fails, and an unbounded one
keeps the result unbounded. Activation may therefore require
publishing a new epoch version under the selected authority before relative calculations
can resume. Exact reads keep the stored epoch's original binding.
An exact epoch resource read selects the latest version of its tenant and epoch key
through the same query. Clock observations, exact resource reads,
and zone completions use the authority cache without loading the epoch catalog.

`validate_timeline` resolves named points and evaluates directed constraints. Each
constraint identifies a predecessor, successor, minimum separation, and optional
maximum separation, each a non-negative `TimeSpan`; the minimum defaults to zero. The
result reports every violated constraint by input index.

Timeline evaluation accepts up to 100,000 points and 1,000,000 constraints in one
task. Point names must be unique, referenced points must exist, and a maximum cannot
be below its minimum.

## Window Algebra

`evaluate_windows` calculates union, intersection, and difference over authority-
bound half-open windows. Adjacent ranges coalesce during union. Every bound in one
request must use the active authority pair, which makes the result suitable for
direct use by routing, scheduling, and optimization tools.
Each output endpoint retains the uncertainty at its input coordinate. When several
input bounds share that coordinate, the result carries their maximum uncertainty.
Difference preserves this metadata on newly exposed cut boundaries as well. The
operations compare nominal coordinates and do not expand ranges by uncertainty.

## Clock Quality

Clock synchronization belongs to node infrastructure. An installation can run
`ntpd-rs` with NTS, hardware timestamping, PTP-backed sources, GNSS, or another
approved reference architecture. Time consumes the resulting observation and
turns it into agent-visible evidence.

The implemented adapter reads one bounded JSON observation from an ntpd-rs Unix
socket. It projects:

- synchronized state and stratum;
- estimated offset in nanoseconds and conservative error bound, a `NanosecondBound`;
- independent source count;
- holdover age when the adapter supplies it;
- NTP/NTS traceability labels and observation time.

`assess_clock` compares the observation with an explicit request policy or the
tenant's stored default. Policy controls maximum error, maximum stratum, minimum
source diversity, and maximum holdover age. An installation without an observation
socket reports an unmeasured system clock: not synchronized, stratum 16, estimated
offset zero and an unbounded error bound, which exceeds every policy. The adapter
reports a computed error bound beyond `2^53 - 1` nanoseconds, or one that is not
finite, as unbounded, and refuses an observation whose offset is not finite or lies
outside the JSON range, so the clock reads as unavailable rather than misstated.

`ClockQualityPolicy` exposes a named builder and read-only accessors. JSON decoding
uses the same validation. Maximum error in nanoseconds and maximum holdover in
seconds must lie in `1..=2^53 - 1`; maximum stratum is `1..=15`, and minimum source
diversity is `1..=u32::MAX`. The published schema declares those bounds. Assessment
requests and persisted policies share this contract.

The readiness probe reports ready while Time observes the configured clock. Mission acceptance remains a policy decision returned by `assess_clock` and
`time://clock/quality`. The clock-derived `time://clock/current` resource includes
the effective policy and measured quality, including holdover age, and
`utcOffsetHoldsUntil`: the instant until which the served instant's TAI-UTC offset holds,
which is the start of the next leap second the active leap-second release lists, the
served instant itself when it lies inside a leap second, or null when the release lists
none. `time://zones/{+zone_id}` likewise carries `offsetHoldsUntil`, the earlier of the
zone's next UTC offset change under the active TZDB and that leap-second boundary, or
null when neither is listed. A client that advances a served instant by elapsed TAI time
keeps every projection exact before those instants; Time states them so that no client
interprets a leap second or zone rule itself.

## MCP Surface

### Tools

| Tool | Permission | Execution | Result |
|---|---|---|---|
| `resolve_time` | `time.authorities.read` | direct | canonical instant and projections |
| `convert_time` | `time.authorities.read` | direct | selected zone and scale projections |
| `assess_clock` | `time.authorities.read` | direct | clock observation, policy, and violations |
| `evaluate_windows` | `time.schedules.expand` | direct | normalized interval set |
| `expand_schedule` | `time.schedules.expand` | Task API required | bounded calendar occurrences |
| `validate_timeline` | `time.timelines.validate` | Task API required | constraint verdict and violations |
| `create_event` | `time.events.write` | direct | owner-scoped event, with its address as `resultUri`, and the index Task a person's own call starts as its related task |
| `cancel_event` | `time.events.write` | direct | cancelled event version |
| `search_knowledge` | `time.authorities.read` | direct | the caller's own events by name; see [Knowledge](#knowledge) |

Every successful tool result contains typed structured content. Tool annotations state
read-only, destructive, idempotent, and open-world behavior and agree with each tool's
permission. Cancelling an event keeps the event and its history, so `cancel_event` is
not destructive.

### Task API

Schedule expansion and timeline validation use the final Task API extension. A normal
tool call returns an instruction to invoke the task form. The Task adapter supports
create, get, update, cancel, list discovery, and task subscriptions.

Tasks persist through `veoveo-task` in the kernel `tasks` schema, and the
SDK's `durable_tasks` adapter serves them over MCP. Ownership includes tenant,
principal, server and data labels, and the Task's surface is the Hub profile the
call arrived on, so a caller reads a Task only through that profile. Creating a Task queues
it. Each process runs the SDK's `TaskWorker` over the runtime's claim stream: a claim
records the process instance as the Task's owner, and the worker decodes the persisted
request and runs it. The stream wakes on `tasks.time`, the channel of Time's own Tasks, so other servers'
Task changes never wake it. A request that does not decode as a Time calculation
settles as failed. Both temporal task types use `Resume` recovery because their
outputs are deterministic under the persisted authority-bound request. When a process
dies, the kernel reaps its instance and returns its Tasks to the queue, where any
replica claims and resumes them; no lease or heartbeat is involved. A lost instance
lock ends the claim stream, and Time then stops serving. Terminal task records retain
for seven days unless a retention pin extends their lifetime, and the Task runtime
prunes the expired ones in batches.

A local shutdown settles nothing. Once stopped, the worker waits up to 30 seconds for
its running calculations, and a calculation interrupted by the stop publishes neither
its result nor a failure: its Task stays with the process instance, whose recovery
queues it when the process ends.

Workers check `ctx.checkpoint()` before scope resolution, after scope resolution,
and after authority and epoch loading. These checkpoints observe requests committed
through another server replica without relying on a shared local cancellation token.
Hosted schedule expansion and timeline validation run finite calculations on Tokio's
blocking pool. The registered async worker retains the original job outside its
cancellable waiter and awaits that job before it exits. Cooperative stop checks occur
at calendar windows, recurrence days, timeline points and constraints, and output
indexing. Public engine methods stay synchronous for library callers. Sorting and
serialization finish between checkpoints; this profile promises neither hard abort
nor a fixed drain latency. Hard process termination follows instance recovery.
A local shutdown stop without durable cancellation prevents result publication and
leaves the request for `Resume` recovery once the instance is reaped; it does not
fabricate a terminal cancellation. The worker passes the Task's cancellation token to
resumable settlement, which withholds a success while the token is cancelled and
settles a durable cancellation committed meanwhile. Entering the shared transition
starts settlement: its internal database awaits and compare-and-set determine the
outcome. A later local stop cannot undo that dispatch, and shutdown may leave its
outcome unresolved until current-state reconciliation. Local token cancellation and
database settlement do not form an atomic operation.

Final calculation settlement goes through TaskRuntime's Resume settlement with the
PreserveFailure policy, `TaskWorker`'s default. If cancellation wins that transition, the executing
worker rereads current state once and settles `CancelRequested` as `Cancelled`
without publishing the calculated result. An already committed terminal outcome
wins. A genuine calculation failure keeps its failure code and message, including
when cancellation precedes its settlement. The worker checks that its instance owns
the Task before attempting a write; every worker write also compares the owner
instance and revision in SQL, so a process whose instance was reaped settles nothing.
Unrelated progress conflicts and storage errors stop execution without being reported
as successful settlement. This path performs no polling.

The installed schedule profile, kept in the monorepo's
[installed harness](https://github.com/BiomaAI/veoveo/blob/0c33cf8a7e5a1d46f953702553ac6643f99c1363/servers/time-mcp/tests/hub_consumers/schedule.rs), selects
completion, cancellation or unfinished process recovery explicitly. Cancellation
and recovery require both delivered and current Working state for the acknowledged
opaque Hub Task identity. Recovery admits one maintained Rust container, observes
its externally signalled exit and same-Pod replacement, then requires the same Task
still Working before accepting delivered Completed and its independently expected
result. A completed Task surviving replacement does not qualify unfinished recovery.

The fixture sets one operation deadline before connecting: 120 seconds for completion
or cancellation and 300 seconds for recovery. Recovery needs room for the kernel to
reap the dead instance before another worker resumes computation. Every nested wait
ends by that operation deadline. The scenario grants
360 seconds of execution and a separate 30-second owner cleanup interval. Actual
listener, caller and crash-watch handles keep their original consuming close futures
and deadlines. The fixture never signals a process itself; Ops must wait for its
persisted armed Task/watch marker. A selected historical UTC daily recurrence can
scan up to one million dates per window while returning a small independent output.
No duration is guaranteed, and an early terminal observation fails qualification.

### Zone Completion

Time advertises `time://zones/{+zone_id}` to preserve slash and plus signs in zone
keys. Completion requests use that exact advertised template after the
`time.authorities.read` check. Clients obtain the reference through `resources/templates/list`; other template
spellings do not select the zone completion handler. Contract and discovery tests
qualify the current template against the typed zone builder.

### Collections

Calendar versions, epoch versions, events, acquired authority releases and packaged
bootstrap authorities each enumerate from a collection root, such as `time://events`.
A page is `{items, limit, nextCursor}` with at most 100 typed records and a null
terminal cursor. Calendar, epoch and event items are their domain records. Acquired
releases use `ReleaseEntry`, a public summary with canonical release URI, dataset,
version label, digest and state; local compiled artifact paths remain internal.
Bootstrap items are complete `TimeAuthorityReference` values. The SQL selects the tenant, and for events the owner, before ordering
and LIMIT. Every epoch version has its own member URI, and the unversioned epoch
resource selects the current version for operational callers.

Calendar, epoch and acquired-release reads are shared within the tenant, and events
are readable only by their owner. Packaged bootstrap references use
`time://authorities/bootstrap/{release_id}`, and tenant-acquired references use
`time://authorities/releases/{release_id}`. The typed reference builder rejects
disagreement between source kind and resource address, and both kinds keep their
original compiler digests. Calendar and epoch versions and compiler references are
immutable, and event changes reach subscribers through the `time` channel. Calendar
creation rejects a document larger than 64 KiB before writing it.

### Resources

| URI | Content |
|---|---|
| `time://clock/current` | current resolved instant with effective policy, measured clock quality and `utcOffsetHoldsUntil` (see [Clock Quality](#clock-quality)) |
| `time://clock/quality` | measured clock-quality record |
| `time://authorities/current` | effective compiler-ready authority references, including bootstrap authorities |
| `time://calendars` | a page of tenant calendar versions |
| `time://epochs` | a page of tenant epoch versions |
| `time://events` | a page of owner-scoped events |
| `time://authorities/releases` | a page of tenant-acquired authority releases |
| `time://authorities/bootstrap` | a page of packaged authority releases |
| `ui://time/now` | Time's App, a self-contained HTML view (see [Apps](#apps)) |

`resources/list` advertises the stable roots, collection roots, documents and the App. Domain
records are reached through the collection pages and exact URI templates. Changes to
domain records invalidate resource contents; the discovery inventory is static and does
not advertise resource-list change notifications.

Calendar, epoch, event and authority pages contain `items`, `limit: 100`, and
`nextCursor`. A client reads the next page by passing the opaque cursor as the root's
`cursor` query parameter, as in `time://events?cursor=<nextCursor>`. SQL applies
the tenant and owner predicates and the cursor position as a keyset condition before
its 101-record lookahead, and indexes cover each order. Each collection has one
statement for its first page and one for the pages after a cursor, so no predicate tests
whether a cursor is present and PostgreSQL's cached generic plan seeks the index past the
position. Calendars and epochs sort by key ascending and version descending, a mixed
order that no row comparison expresses. Their next-page statement joins two seeks of
the page index with `UNION ALL`, the cursor's key below its version and then the keys
after it, each limited to one page. Events sort by
TAI seconds, nanosecond, then event key ascending. These positions use immutable
fields. Each page observes the records present at its read. Inserts before its position
appear on a fresh walk.

Subscribe to the collection root to invalidate its pages. Cursor URIs do not accept
separate subscriptions. A client that pages a collection rereads its current page
after a root notification.

Resource templates expose:

```text
time://docs/{doc_id}
time://zones/{+zone_id}
time://authorities/releases/{release_id}
time://authorities/bootstrap/{release_id}
time://calendars/{calendar_id}/versions/{version}
time://epochs/{epoch_id}
time://epochs/{epoch_id}/versions/{version}
time://events/{event_id}
time://events/{event_id}/description
```

Completions enumerate the packaged IANA zones and visible calendar, version,
epoch, and event ids. Store-backed completion queries apply tenant and event-owner
predicates, prefix matching, distinct selection, and ordering in SQL before fetching at
most 101 candidates. MCP returns 100 values and sets `hasMore` when a
further candidate exists. It reports a total only when the complete match set fits.
Stored IDs are lowercase printable ASCII, so an ID prefix matches case-insensitively and
becomes the half-open key range `[prefix, successor)` that the `COLLATE "C"` indexes
seek. Every character compares literally, and a prefix with any other character matches
nothing. Version completion matches the leading digits of each version number.
Calendar-version and epoch-version completion narrow their SQL query to the selected
`calendar_id` or `epoch_id` when the client supplies that argument in completion
context.
Calendars, epochs, authorities, the clock policy and events emit resource updates.
Every row change of a Time table notifies the `time` channel with the table, the
operation, the row key and the tenant. Each replica's change watcher maps the table
to the subscribable resources it can alter and tells only that tenant's listeners:

| Table | Resources updated |
|---|---|
| `time.event` | `time://events` and `time://events/{event_id}` |
| `time.epoch` | `time://epochs` and `time://epochs/{epoch_id}` |
| `time.calendar_version` | `time://calendars` |
| `time.active_authority` | `time://authorities/current` and `time://clock/current` |
| `time.clock_policy` | `time://clock/current` |

A `subscriptions/listen` request listens to the hub of its caller's tenant, which the
watcher keeps while a listener holds it. Notifications are wake signals: a subscriber
rereads the resource under its own authorization. When the listener connection
returns after a loss, the watcher asks every listener to reread each resource it
watches, because PostgreSQL does not replay notifications sent while it was
disconnected.

### Skills

How an agent uses Time is in its skills, which a host loads when a task needs one. The
server's `instructions` say what it is and name each skill's address, and the skill text
names the tools as callers see them through the Hub, `time__{tool}`:

| Skill | Guidance |
|---|---|
| `resolve-a-time` | read the active releases, resolve each accepted expression, a civil time's gaps and overlaps, convert, pass the `TimeInstant` on unchanged, windows, clock checks and events |
| `expand-a-calendar` | read a calendar version, resolve the horizon, `expand_schedule` as a Task, half-open windows, and publishing a version |
| `validate-a-timeline` | points and constraints for `validate_timeline` as a Task, and reporting violations |
| `update-time-authorities` | sources, acquisitions, activating a staged release with its versions, and the clock policy |

Each skill file is a resource of the server under its document policy,
`time.authorities.read`.

### Prompts

Each prompt states its task and names the skill that says how:

| Prompt | Task | Skill |
|---|---|---|
| `resolve_operational_time` | resolve one expression, in a zone when given | `resolve-a-time` |
| `expand_operational_calendar` | expand a calendar version over a horizon | `expand-a-calendar` |
| `validate_mission_timeline` | validate a timeline's points and constraints | `validate-a-timeline` |

### Apps

Time ships one App under the SDK's MCP Apps contract:

```text
URI            ui://time/now
MIME           text/html;profile=mcp-app
title          Time
display modes  inline, fullscreen
document       assets/now.html
```

Time declares the App in its typed `Routes` with the SDK's `RoutesBuilder::app` and its
links with `RoutesBuilder::app_tools`, so discovery, reads, registration requirements and
the capability derive from the same table as every other route. `resources/list`
advertises `ui://time/now` beside Time's other resources, with its title, a description
and a clock icon as a `data:` URI of an SVG image. `time.authorities.read` admits its
listing and its read, as it admits every Time resource, and the read returns the
document as text under the App MIME type. `initialize` declares the
`io.modelcontextprotocol/ui` extension with that MIME type.

The document is one HTML file with inline style and script: no external network, no
framework and no build step. Its own Content Security Policy is `default-src 'none'`
with only inline script and style. A frame sandboxed with `allow-scripts` alone submits
no form, so the view acts on buttons and the Enter key. The runtime image carries it at
`/usr/share/veoveo/time/now.html`, the default of `--app-html` (`VEOVEO_APP_HTML`), and
`openshell/run` names the checkout's copy. Time reads the file once at startup through
the SDK's `AppHtml`, which refuses a missing, empty, non-UTF-8 or larger than 2 MiB
file, so a bad asset stops startup rather than serving a broken App.

The view performs `ui/initialize` declaring `availableDisplayModes` `inline` and
`fullscreen`, applies the host context's theme, style variables and display mode, and
then sends `ui/notifications/initialized`. Inline it is a compact card: the current
time in the caller's zone, its UTC and military DTG forms, the next scheduled event and
the resolver. Fullscreen it is a page that adds every projection of the current
instant, the clock quality against the effective policy, the caller's events and the
tenant's calendars. The card asks for `fullscreen` with `ui/request-display-mode` when
the host offers that mode, and the page asks for `inline` when the host offers it.

After initialize the view reads Time's own resources and renders from them, without
waiting for a tool result:

| Resource | Use in the view |
|---|---|
| `time://clock/current` | the current instant with its projections, `utcOffsetHoldsUntil`, clock quality and effective policy, and the TZDB release a civil expression names |
| `time://zones/{+zone_id}` | the current time and `offsetHoldsUntil` in the caller's zone: the first of the host context's `timeZone`, the browser's zone and `UTC` that the active TZDB knows; conversions and civil expressions use that zone |
| `time://events` | the caller's events: the scheduled ones in due order, and how many are due or cancelled |
| `time://calendars` | the tenant's calendars, each one the view can expand |

Three tools carry `_meta.ui` `{resourceUri: "ui://time/now", visibility: ["model", "app"]}`;
every other tool, including the administration tools, carries no App link, so no App
can call it. The view calls them by these names:

| Tool | Use in the view |
|---|---|
| `resolve_time` | resolves the expression the person types, read as a military DTG, RFC 9557, RFC 3339, Unix seconds or a civil time in the caller's zone, or in the format the person chooses |
| `convert_time` | projects a resolved instant into the caller's zone and into TAI, TT and GPS time, and an event's due instant or an occurrence's start into the caller's or the calendar's zone |
| `expand_schedule` | expands a calendar over the seven days after the instant the clock panel shows as an MCP Task, which the view polls with `tasks/get` at the Task's poll interval and can cancel with `tasks/cancel` |

Wall-clock times come from `convert_time` and resource reads, and durations, such as how
long until an event or how long an occurrence lasts, are differences of TAI
coordinates, which are elapsed time. The view therefore interprets no zone rule or leap
second itself. Time's numbers stay within the JSON range, so the view sends instants
back as it read them. The expansion horizon is a window the person chooses rather than a
measurement, so its bounds are `resolve_time` results for the TAI coordinates of the
instant the clock panel shows and seven days later, which carry no uncertainty, rather than the
clock's instant with its measured uncertainty.

The view sends MCP's `subscriptions/listen` with
`{"notifications":{"resourceSubscriptions":["time://events","time://clock/current","time://calendars"]}}`,
which the host forwards to Time. Time's `notifications/subscriptions/acknowledged` marks
the resources it accepted as live, and each `notifications/resources/updated` `{uri}` is a
wake to read that resource again; the events wake also rereads the clock, so times until
events start from a fresh instant. The host relays these messages unchanged under the
view's own request id.

A listen can end: the host ends it when its bearer expires, when the session ends, when
the catalog or the person's selection changes, or when its stream breaks, and then answers
the listen's request id with a final response or error. Unless the view ended the listen
itself, by cancelling it or at teardown, the view listens again with a fresh request id
after a backoff that starts at one second, doubles up to thirty seconds and returns to one
second after each acknowledgement. Updates during the gap are not replayed, so after every
acknowledgement the view reads each resource it listens to again. The header says Live
only while a listen is acknowledged (Partly live when Time accepted some of the
resources), Connecting before the first acknowledgement and Reconnecting… between a
listen's end and the next acknowledgement. A host that answers -32601 does not forward
listens: the view says live updates are off, does not retry, and Refresh reads current
state. The view reads again only on a wake, after an acknowledgement and when the person
presses Refresh, never on a timer of its own; the backoff schedules a listen, not a read.
It ends its listen with `notifications/cancelled` naming its request.

The clock ticks between reads. Each read of `time://clock/current` anchors its served
instant at the midpoint of the read's request and response on the browser's monotonic
clock, `performance.now()`, and the panel advances that TAI instant by the monotonic time
elapsed since, never by the browser's wall clock. TAI seconds, GPS week and seconds, and
the Julian TAI day advance exactly, because none of them has leap seconds. UTC, Unix
seconds and the military DTG advance with the served TAI-UTC offset until
`utcOffsetHoldsUntil`, and the local time with the served zone offset until the zone's
`offsetHoldsUntil`. A field that reaches its boundary stays at it and asks the person to
Refresh, so the view never guesses a leap second or a daylight-saving change. The panel
shows whole seconds, the instant and age of its last read, and the served uncertainty at
that read; the advanced time can differ from Time's by the read's one-way latency and
the browser clock's drift. Times until events and the resolved time's distance from now
advance with the panel. The display updates at each displayed second; that update reads
nothing.

It reports its height with `ui/notifications/size-changed` whenever its layout changes;
ticking digits are fixed-width, so ticking alone changes no size. It answers
`ui/resource-teardown` after ending its listen, its Task polling and its tick; a Task it
started keeps running and stays the person's. A failed read or call, including an
authorization refusal, appears in the panel that made it, and the rest of the view keeps
working. Every control is a button or an input reachable from the keyboard, with a
visible focus ring; status and error lines are announced politely to assistive
technology.

## Knowledge

Time expresses the knowledge contract, `ai.veoveo/knowledge`, with the SDK's ready-made
PostgreSQL search: its template `time://events/{event_id}` is the collection
`time.events`, and `search_knowledge` finds a person's own events by their name, under
the same rule as `time://events`. A query may be words or media, as the contract
allows; an event holds only its name.

- **Columns.** `time.event` carries `knowledge_text`, generated from its name,
  `knowledge_vector` and `knowledge_model`, with their GIN and HNSW indexes, in
  migration `0002_knowledge.sql`. An event's key is unique across tenants by its
  UUIDv7, and a hash index on `event_key` keys the SDK's reads and writes of one event,
  leaving key ranges to `event_owner_key`. The index reads an event's name by its key
  alone, which its statement's marker says, and pgvector comes from the installation's
  `_extensions` schema.
- **Read rule.** `time.knowledge_readable(e time.event, caller jsonb)` admits an event of
  the caller's tenant that the caller owns, the rule the event listing uses. A hit is the
  event's URI, its name as title, and a snippet of its due instant and state.
- **Embedding.** `create_event` indexes the new event through the SDK after it commits:
  for a person's own call in a Task named in its result, for another server's call
  before it returns. Embedding is called for the event's owner, with the event's name as
  the item. Until its vector is stored, an event is found by words. An event result
  carries no indexing outcome: a failure is the index Task's, and for another server's
  call it is logged, the event found by its words. A repeated call with the same
  idempotency key indexes the event again.
- **Calls.** Time declares use of `embedding.embeddings.create` when it registers. It has
  no network policy of its own: it runs in the factory, whose base policy
  (`kubernetes/policies/factory-base.yaml` of the installation template) already admits
  the Hub's token endpoint and the public host. Its routes declare `starts_tasks`, and
  its Task worker runs the index Tasks with its calls for each Task's owner.
- **Not yet searched.** Calendar and epoch versions, which are immutable and addressed
  by key and version.
- **Skill.** `resolve-a-time`'s events guidance says how to call `time__search_knowledge`
  and read a hit.

### Event meaning

Pair the event template with its `application/ld+json` description through
the [SDK ontology contract](https://github.com/VeoveoAI/veoveo-hub-sdk/blob/main/crates/veoveo-hub-sdk/DESIGN.md#ontology).
An event record is a `http://www.w3.org/ns/prov#Entity` and a
`https://veoveo.ai/vocab/TimeEvent`. The latter identifies a scheduled
trigger, including a trigger that is now due or cancelled. Use the same
types for search and apply a type restriction before ranking. The event's
native URI is the subject. Its current state and TAI coordinates remain on
the native record. Reopen that record under the ordinary tenant and owner
predicate for every description read.

The event's due instant binds two releases. Link to each readable original
release with [dcterms:references](https://www.dublincore.org/specifications/dublin-core/dcmi-terms/#references).
Resolve each stored ID against the tenant's acquired or packaged authorities
and use its actual native URI. The target is a [Dataset](https://schema.org/Dataset).
Never substitute the currently active release, guess a bootstrap address or
expose an unreadable target. The event remains available if a release is no
longer readable. A reader can follow the authorized links to check the
version and source digest used to interpret the instant.

Declare this pattern once in the SDK SHACL shape. Its target class is
`TimeEvent` and its optional outgoing `dcterms:references` path has class
`https://schema.org/Dataset`. Share the full term IRIs with the reader.
The native `time://events/{event_id}/description` has no store freshness.
The original acquired and packaged authorities each have a separate no-store
Dataset description under `time://authorities/releases/{release_id}/description`
and `time://authorities/bootstrap/{release_id}/description`. Each repeats
its own ordinary authority read. It asserts only the Dataset class, without
additional neighbors or a grant inferred from an event.

Register `event_relationships` through the SDK relationship role with the
existing Time read policy and caller-bound keyset paging. It accepts an event
subject and returns the same directed statements as the event description.
Outgoing and both directions expose its currently readable original release
references. Incoming alone is an empty page. A different predicate yields
an empty page. Reopen the exact event under the owner predicate before
returning any page. Resolve each release independently under the native
authority reader, and omit an unavailable target without identifying why.
The reader only traverses event subjects and does not enumerate other
people's events from a release.

## Events

Events are owner-scoped durable records. Creation validates an authority-bound due
instant and uses a principal-scoped idempotency key. `create_event` takes the due
instant from a `resolve_time` result and returns the event as its product: the record,
`Product<Event>` with `resultUri` `time://events/{event_id}`, the event in `metadata`,
and one generated resource link to that same address. The row stores the instant's TAI
coordinates and `due`, the earliest UTC microsecond that does not precede it under the
active authority; an instant inside a positive leap second becomes due at the start of
the next second. Cancellation updates the record under optimistic concurrency.

Each process runs one due loop. It reads the earliest `due` of a scheduled event
together with the database clock, sleeps for the difference or until an event change
or a listener reconnect wakes it. It then moves the scheduled events whose `due` has
passed to `due`, advancing each version and body, in batches of at most 500, the earliest
first. Each batch is one statement, and the loop repeats it until a batch comes back
short, so a backlog after an outage becomes a run of short statements. Replicas run the
same statement: `FOR UPDATE SKIP LOCKED` gives each replica different rows, and the
`scheduled` predicate changes each event once. An event that became due while no process
ran changes at the next start. The row trigger then notifies subscribers on every
replica. An event whose version is exhausted stays scheduled rather than failing the
statement for others.

The installed future-event consumer arms the stable event-root subscription before
creation and reads the current authority-bound clock to construct checked TAI
coordinates. Delivered invalidations require matching uncached event reads;
Scheduled and Due are separate assertions. A deliberately disconnected interval
qualifies current-state reconciliation rather than notification replay.
The profile owns one 300-second operation and 30-second cleanup interval, retains
ambiguous creation intents, and cancels only acknowledged owned Scheduled events.
Due and cancelled event records remain for operator retirement. Agent wake scheduling uses
these public resources through the agent's own owner identity and policy.

Event reads, collections and optimistic transitions bind both the tenant and
authenticated owner in SQL. Completion applies the same owner predicate before its
limit. The catalog decodes only the records selected by those queries.

## Administration Tools

Tenant administration uses MCP tools over the same typed temporal models, catalog and
task state as the domain tools. Every tool requires a permission that carries the
`administer` risk, so the Hub grants it only to roles that allow that risk.

| Tool | Permission | Operation |
|---|---|---|
| `list_sources`, `get_source` | `time.authorities.inspect` | read registered authority sources |
| `create_source` | `time.authorities.administer` | register a source, idempotent by key |
| `replace_source` | `time.authorities.administer` | replace a source under optimistic concurrency |
| `list_acquisitions`, `get_acquisition` | `time.authorities.inspect` | read acquisition progress |
| `start_acquisition` | `time.authorities.administer` | start an idempotent acquisition |
| `cancel_acquisition` | `time.authorities.administer` | request cancellation |
| `list_active_authorities` | `time.authorities.inspect` | read active family pointers |
| `activate_release` | `time.authorities.administer` | preflight and activate a staged release |
| `create_calendar` | `time.calendars.write` | publish an immutable calendar version; the same version again with the same content answers it |
| `create_epoch` | `time.epochs.write` | publish an immutable epoch version, idempotent as a calendar's |
| `replace_clock_policy` | `time.clock-policies.write` | replace the clock policy under optimistic concurrency |

Releases, calendars, epochs and the clock policy are read through Time's resources.
An acquisition is a durable job with its own idempotency, phases and cancellation:
`start_acquisition` returns its record, and `get_acquisition` reports its progress.

`list_sources`, `list_acquisitions` and `list_active_authorities` all use the shared
collection tool request `{filters, limit?, cursor?}` and canonical `Page` result.
Their filters are the empty typed object. Limits default to 100 and are bounded to
1..=100. SQL reads one row past the limit. Sources sort by unique source ID ascending;
acquisitions sort by UUIDv7 acquisition ID descending. Their cursors bind family,
tenant, filters and limit, and are opaque bounded tokens. A token reused under a
changed selection is refused before SQL.

`list_active_authorities` uses `Page<ActiveAuthorities>` even though at most two
families exist. It sorts by dataset family (`leap_seconds`, then `tzdb`) and supports
the same continuation algorithm at smaller limits. Each closed
entry contains `pointerVersion` and `release`, an admitted active `AuthorityRelease`.
The positive pointer version advances independently of the release's `recordVersion`.
An operator passes the selection's `write_guard()` as
`ActivateReleaseRequest.expected_active_pointer_version`; the method constructs
`TimeWriteGuard::Existing(pointerVersion)` rather than using the release version.

The catalog reads pointers and releases from one snapshot and admits their tenant,
key, family, active state and stored body relationships. A visible invalid
pointer fails the read. An omitted family has no persisted pointer and uses
`TimeWriteGuard::Absent` for its first activation; an empty page means neither
family has a persisted pointer. Bootstrap effective references belong to
`time://authorities/current` and do not invent persisted pointer versions.

## Persistence

Time keeps its catalog in the PostgreSQL schema `time` of the installation database.
The Hub creates the schema, owned by the group role `server_time`, when Time
registers. At startup Time takes that role on a dedicated connection and applies the
migrations in `migrations/`, so the group role owns every object and the history lives
in `time._sqlx_migrations`. Concurrent replicas wait on the migrator's advisory lock,
and a changed checksum of an applied migration stops startup.

The runtime's private `persistence/` modules own the queries, driver records,
mutation drafts and validation. `PlatformStore` supplies the pool and platform
identity; the connection logs in as the registration's own login. Every statement is a
file in `src/persistence/queries/`, run through `query_file_as!`, `query_file!` or
`query_file_scalar!`, which check it against the migrated schema at compile time.
`.cargo/config.toml` sets `SQLX_OFFLINE`, so every build reads the workspace's committed
`.sqlx` metadata, which `cargo sqlx prepare --workspace` regenerates against a database
with the kernel migrations and Time's migrations applied. Native fixture statements live
in `src/tests/queries/`.

`persistence::conformance` holds these statements and the `time` schema to core's server
schema rules. Every statement binds the tenant, bounds its rows and reaches them through
an index in a generic plan, and every table has a primary key, an index behind each
foreign key and a comment stating its retention. The due loop's two statements read every
tenant and say so in an exemption marker. Version completion marks its scan, because a
decimal prefix of a version number is no range of a `bigint` index.

Catalog calls retain source, release, acquisition, calendar, epoch and event ID types
through the persistence interface and into the driver: the IDs, the persistence
vocabularies and `TimeAcquisitionPhase` bind as `text` through their `postgres` hooks,
which the `runtime` feature enables, and tenants and principals bind as `uuid`.
Contract-only consumers resolve no database dependency. Calendar, epoch and
existing-record guards use `TimeVersion`. Collection queries receive typed seek
positions only after `Pager` admits the contextual token. Calendar, epoch and event
positions retain their domain IDs and ordering coordinates. Completion selects one of eight fixed queries through `TimeCompletion`, and
an ID prefix reaches SQL as its typed key range. Tenant and event-owner predicates,
keyset positions, sorting, distinct selection and limits execute in SQL.

Public Time IDs accept bounded prefixed names because bootstrap authority provenance
can name image-provided releases. Stored keys are the prefix followed by a lowercase
hyphenated UUIDv7; `validate_key` and the schema's `time.is_key` check admit the same
form. Public syntax does not establish that a stored record exists. Bootstrap
references keep their public spelling and are not converted into database keys. The
Time contract defines JSON bodies and cursor versions.

| Table | Key | Responsibility |
|---|---|---|
| `time.source` | tenant, source key | registered IANA source endpoints and media policy |
| `time.authority_release` | tenant, release key | immutable release provenance and lifecycle |
| `time.active_authority` | tenant, dataset kind | one optimistic pointer per tenant and family |
| `time.acquisition` | tenant, acquisition key | idempotent acquisition state and progress |
| `time.calendar_version` | tenant, calendar key, version | immutable operational calendars |
| `time.epoch` | tenant, epoch key, version | versioned named physical instants |
| `time.event` | tenant, event key | owner-scoped scheduled events |
| `time.clock_policy` | tenant | tenant clock acceptance policy |

Tenants and owners are `uuid` columns without foreign keys into the identity schema.
Vocabularies are `text` with a `CHECK` listing their spellings, and counters are
`bigint` with a `CHECK` for their range. Each row's `body` is a `jsonb` object holding
the public document. Unique constraints admit one acquisition and one event per tenant,
owner and idempotency key, and one release per source and digest. Records that keep
their creator's provenance store the tenant key and owner key beside their owner.
Every table carries the `kernel.notify_change` row trigger and a comment stating its
retention: every row stays for the life of its tenant, and Time deletes none.

Time records every timestamp at microsecond precision, the precision of `timestamptz`,
so a JSON body and its columns name the same instant on every platform clock.
`admission::stored_timestamp` drops the nanoseconds below the microsecond.
`AuthorityReleaseValue::build` applies it to retrieval and validation times, and the
catalog applies it to acquisition times before serializing the body.
`admission::stored_deadline` rounds an event's due instant up to the next microsecond,
so the due loop never fires an event early. Release and acquisition decoding rejects a
finer timestamp, and persistence validation rejects one bound to a column. The database
clock sets `created_at`, `updated_at` and `activated_at`.

### Version Guards

`TimeVersion` admits positive integers through `2^53 - 1`. Source replacement,
event transitions and release activation require it. Clock-policy replacement and
active-pointer admission use `TimeWriteGuard::Absent` or `Existing(TimeVersion)`;
serialization keeps the established numeric zero/positive representation. Source
creation keeps its separate `record_version: 0` request sentinel. These request
schemas reject values outside their storage range before dispatch.

Every lifecycle increment checks the storage maximum. Exhaustion fails the write
without wrapping, resetting or changing the stored value. Release activation checks
both proposed versions before dispatch. Retirement increments the previous release
inside that transaction with a below-maximum version predicate; failure rolls back the
candidate release and pointer together. The schema keeps every stored version
positive.

### Acquisition Phases

`TimeAcquisitionPhase` owns queued, downloading, validating, complete, cancelling,
cancelled and failed spellings across the public contract, worker, driver and schema.
The database rejects unknown phases before changing a row; contract-only consumers
use the same vocabulary without database dependencies. Status and phase keep their
separate transition responsibilities.

### Retained Catalog Metadata

`catalog/records.rs` converts SQL-selected rows into public values. It checks each
stored key against the typed ID in the JSON body. The schema keeps calendar and epoch
versions positive and event and epoch nanoseconds below one billion. SQL applies
tenant and event-owner visibility before this conversion; a visible inconsistent record
fails its read or page without being dropped from the results. Reads never repair or
rewrite retained data.

| Entity | Body fields that must agree with the row | Values taken from lifecycle columns |
|---|---|---|
| Source | ID, name, dataset kind, URL, content type, enabled flag | record version |
| Authority release | release and source IDs, dataset kind, version label, URL, digest, artifact path, retrieval and validation times | state, record version |
| Acquisition | acquisition and source IDs, expected digest | status, phase, staged release ID, record version, creation and update times |
| Calendar | ID, version, name, zone | none |
| Epoch | ID, version, name, TAI seconds and nanosecond | none |
| Event | ID, name, due TAI seconds and nanosecond | state, record version |

Lifecycle columns can advance while a valid JSON body keeps its earlier state and
version. Retirement uses this rule for release state and version. Public contract
models decode every body; zero, overflowing, missing and nonnumeric versions fail.
Calendar and epoch versions describe immutable identities and must agree with their
columns. Acquisition updates preserve creation time, source and expected digest,
and SQL version predicates fence competing updates. Diagnostics identify the entity
and field without quoting stored content.

`catalog/clock.rs` checks the clock policy's tenant, converts stored signed scalars
without narrowing, and admits the policy and version through their contract types.
The schema's checks hold the same ranges as the policy builder. Invalid scalar
diagnostics name the field without quoting stored values.

Every stored instant fraction must be within `0..=999999999`. Each instant binding
and packaged bootstrap pair must use distinct release IDs for TZDB and leap seconds.
Reference decoding checks repeated URI/ID agreement, source location, dataset roles
and nonblank labels. The public instant and Unix/TAI schemas declare the same
subsecond range. Zero-version update requests apply only to an absence guard.

Time decodes only the current body format and supplies no historical-body adapter.
Changing a stored body format or a bootstrap identity starts from a fresh schema. Epochs
and events that reference a withdrawn packaged authority are recreated rather than
reinterpreted under a new release. Acquired authority releases keep their stored
identities and artifacts. Bootstrap IDs are derived by the server and have no
configuration override or alias.

`persistence/active.rs` reads tenant pointers and the releases they select in one
repeatable-read transaction. The release query applies tenant, family, key and
active-state predicates. A visible pointer without a matching release fails the read;
only an absent pointer permits bootstrap selection during reload. Pointer admission
checks its tenant, positive version, stored release-ID syntax and previous-release
history. Catalog decoding then checks the selected release body. These checks leave
stored records unchanged and apply after every restart.

Compiled authority products live in the release directory, acquisition scratch data
in the acquisition directory, removed at terminal completion, and Time's registration
key in the key directory. In a factory sandbox `openshell/run` puts all three under
`/sandbox/state/time` on the sandbox's persistent disk; by default they are under
`/var/lib/veoveo/time` (see [Deployment](#deployment)).

## Authorization

The Hub grants permissions, and Time checks every request against them again.
`TimePermission` names nine permissions in Time's namespace:

| Permission | Resource | Access | Grants |
|---|---|---|---|
| `time.authorities.read` | `time.authority` | read | `resolve_time`, `convert_time`, `assess_clock`, every resource and template, prompts, resource listing and completions |
| `time.schedules.expand` | `time.schedule` | read | `evaluate_windows` and the `expand_schedule` Task |
| `time.timelines.validate` | `time.timeline` | read | the `validate_timeline` Task |
| `time.events.write` | `time.event` | write | `create_event` and `cancel_event` |
| `time.authorities.inspect` | `time.authority` | read, administer risk | `list_sources`, `get_source`, `list_acquisitions`, `get_acquisition`, `list_active_authorities` |
| `time.authorities.administer` | `time.authority` | write, administer risk | `create_source`, `replace_source`, `start_acquisition`, `cancel_acquisition`, `activate_release` |
| `time.calendars.write` | `time.calendar` | write, administer risk | `create_calendar` |
| `time.epochs.write` | `time.epoch` | write, administer risk | `create_epoch` |
| `time.clock-policies.write` | `time.clock-policy` | write, administer risk | `replace_clock_policy` |

The ready `Routes` table owns access policy, discovery and dispatch. It derives
`ai.veoveo/authorization` for registration and MCP Discover, and derives tool
annotation hints from each native permission definition. Handlers receive the
current admitted identity; the host checks policy before routing or starting a Task.
Operational task and subscription admission also consults that same derived table.
A missing route is undeclared. Native templates use literal roots, whole scalar
path segments, terminal reserved tails and optional query expansions; there is no
separate lexical authorization template table.

Ordinary hosted behavior tests exercise admitted and denied permissions, Task
admission, owner isolation and resource behavior. Structural associations come from
typed construction, with no compliance profile or runtime certification runner.

The forwarded token also carries the caller's principal, tenant, roles, data labels
and invocation authority. Task and event ownership is derived from that identity.

Time declares no audit classes. The Hub records each call's admission and
completion under the SDK's `mcp.*` classes, with Time as the target server.

## Registration

Time has a required immutable `VEOVEO_DEPLOYMENT_ID` (`--deployment-id`), allocated
by trusted provisioning. Its registration, forwarded-token trust and Task runtime
share this identity. A process restart keeps the same ID and private key directory;
a new build/contract/endpoint uses a new admitted deployment rather than rebinding it.

`--describe-registration` prints native public `ClientMetadata` JSON and exits. It
requires only deployment ID, `--public-base-url` and `--key-directory`; no Hub issuer,
initial access credential, database connection or telemetry startup is used. Both
offline description and serving use `KeyDirectory::prepare`, deriving authorization
from the same typed routes. Preparation creates/reuses the private signing key but
creates no registration credentials. Trusted admission binds this exact metadata.

Serving discovers the Hub's registration endpoint from `VEOVEO_HUB_ISSUER` and calls
`resume_or_register` with the deployment's key directory. Initial registration uses
`VEOVEO_REGISTRATION_SECRET`, either namespace bootstrap or a one-use scoped
admission. Native `registration.json` persists the returned private ClientInformation
(mode0600), including management credentials and the explicit shared-schema database
grant. Resume validates exact metadata/key/Hub authority and preserves the private
original database grant only for that same verified registration. A missing/expired
remote registration requires freshly issued scoped admission, never automatic
namespace/global fallback. Reissuance/retirement remains trusted operator work.

The issued login starts the process instance, migrates Time's schema and serves.
On SIGTERM or Ctrl-C serving and the instance stop; saved registration is retained
for resume. The Hub can still prune a login after its configured orphan grace.
Explicit retirement is RFC7592 delete. Time adds no renewal loop or static trust/DB
credentials. Core Task claims and recovery remain restricted to this deployment.

## Deployment

Time is served from its factory sandbox. A branch of Time's Lore repository that has
an executable `openshell/run` gets one OpenShell sandbox, which the Hub's
[factory sandboxes](https://github.com/VeoveoAI/veoveo-hub/blob/main/crates/veoveo-hub/DESIGN.md#factory-sandboxes)
build and run. `openshell/image/` is its environment: the Rust toolchain, CA roots and
`tzdata`, and nothing else; the installation mounts Lore's command line, which fetches
the branch. Every start fetches the branch into `/sandbox/src` and runs `openshell/run`,
which builds the release binary from the checkout and then becomes the server. The
sandbox runs as UID 10001, and its writable paths are its persistent disk `/sandbox`
and `/tmp`. `openshell/run` keeps Time's state on that disk under `/sandbox/state/time`:
the registration keys in `keys`, acquisition scratch in `acquisitions` and compiled
releases in `releases`, so all of it survives every restart, as do the build output
in the checkout's `target/` and Cargo's crates under `/sandbox/.cargo`. A push that
changes `openshell/image/` or `openshell/policy.yaml`, or the first push after the
installation changed its factory template, gives the branch a new sandbox with an empty
disk, on which Time registers again with its instance token under the
same deployment.

The Hub supplies `VEOVEO_DEPLOYMENT_ID`, `VEOVEO_PUBLIC_BASE_URL`, `VEOVEO_PORT`,
`VEOVEO_HUB_ISSUER` and `VEOVEO_REGISTRATION_SECRET`, a provider placeholder. Time
listens on that port and serves MCP at `{public base URL}/time/mcp`, the endpoint it
registers. It registers before it serves and receives from that registration its
database login, in its branch's data environment, and the trust for forwarded tokens;
later starts resume the saved registration. The Hub reaches Time only through
authenticated OpenShell `ForwardTcp` to the sandbox's port and preserves the
registered URI, Host and token audience. Time reaches the Hub's HTTPS origin for
registration and issuer metadata with the workload's CA roots and hostname
verification.

One sandbox serves a branch, so one process holds that branch's acquisition
artifacts. Activation, due transitions and change notifications coordinate through
PostgreSQL, which holds the durable state. Time connects to PostgreSQL directly,
without a pooler that multiplexes sessions, because its instance lock and change
listener hold session state.

Time fetches authority sources over HTTPS from the endpoints tenant administrators
record; what it may reach is its sandbox's policy, which for a factory instance is the
installation's base policy plus any rule in `openshell/policy.yaml`. Offline
installations use the bootstrap TZif and leap-second files of the environment's
`tzdata` and can stage content through an approved internal HTTPS endpoint.

The root `Dockerfile` builds the release image: a `runtime` stage with CA roots,
`tzdata` with `zic`, the binary and the App document at
`/usr/share/veoveo/time/now.html`, running as UID 10001 with a read-only root
filesystem and state under `/var/lib/veoveo/time`, the paths Time uses when
`openshell/run` does not set them. `openshell/run` passes the App document of the
checkout it builds, so a push changes the App with the binary.

The optional ntpd-rs observation socket is supplied with
`--ntpd-observation-socket` or `VEOVEO_NTPD_OBSERVATION_SOCKET`. A node deployment mounts that Unix socket and grants the
Time process read/connect access according to the installation's clock architecture.

## Cross-Domain Use

Map requests can carry canonical `TimeInstant` values for departure time, restriction
validity, traffic snapshots, weather windows, tides, and authority-effective routing.
Optimization can expand calendars and validate timeline constraints before assigning
vehicles, crews, facilities, and route legs. Frames can use mission-relative epochs for
sensor and platform transformations while keeping Earth geography in Map.

Examples of agent requests include:

- Resolve `141530ZJUL26`, then convert it to the warehouse and destination zones.
- Assess whether this node meets a 5 ms error budget with two independent sources.
- Expand calendar version 4 across the convoy planning horizon through the Task API.
- Validate that border clearance follows arrival by 15 to 45 minutes.
- Create an event at H-hour plus 90 seconds and subscribe to its resource.
- Intersect crew availability, port access, and daylight windows.

## Implementation Map

| Path | Responsibility |
|---|---|
| `src/contract/` | strong ids, time expressions, calendars, events, admin models |
| `src/authority.rs` | TZif context and IANA leap-second interpretation |
| `src/engine.rs` | resolution, projection, recurrence, timelines and engine authority checks |
| `src/engine/windows.rs` | interval-set algebra with input endpoint metadata |
| `src/clock.rs` | observation adapter and clock-policy assessment |
| `src/contract/clock_policy.rs`, `src/contract/version.rs` | validated policy builder, numeric request schemas, positive versions and optional-row guards |
| `src/contract/permissions.rs` | `TimePermission` names, resources, access and risks |
| `src/catalog/clock.rs` | checked stored clock-policy scalars, identity and version |
| `src/contract/instant.rs` | checked subsecond values, instant metadata and lossless total-coordinate conversion |
| `src/contract/authority.rs` | checked release references, effective authority pairs, derived bindings and wire adapters |
| `src/contract/resolution.rs` | resolved instant/release agreement, read-only metadata and flat projection wire fields |
| `src/contract/window.rs` | checked half-open bounds, authority agreement and metadata-preserving intersection |
| `src/catalog.rs`, `src/catalog/pages.rs` | typed catalog operations, domain body decoding, collection envelopes and completion |
| `src/catalog/records.rs` | current body/key and indexed-field checks, lifecycle-column decoding and redacted metadata errors |
| `src/persistence/` | private typed query/mutation interfaces, driver records, admission and SQL visibility |
| `src/persistence/active.rs`, `src/persistence/activation.rs` | pointer/release snapshot admission and the locked activation transaction |
| `src/persistence/due.rs`, `src/due.rs` | the due statement and the per-process due loop |
| `src/changes.rs` | Time's schema and channel, the change watcher and tenant subscription hubs |
| `src/mcp/subscriptions.rs` | tenant-scoped `subscriptions/listen` admission |
| `src/index.rs` | collection-bound opaque cursors and page envelopes |
| `src/registry.rs` | request-validated tenant contexts, isolated engine state and preflight-bound activation |
| `src/catalog/activation.rs` | private observed activation drafts and their publication |
| `src/acquisition/` | bounded download, validation, compilation, staging, cancellation |
| `src/mcp.rs` | MCP tools, resources, templates, completions, subscriptions |
| `src/mcp/administration.rs` | tenant administration tools |
| `src/mcp/requirements.rs` | route-derived authorization and operational admission |
| `src/mcp/declarations.rs` | registration identity |
| `src/prompts.rs` | reusable temporal interaction prompts, each naming its skill |
| `skills/` | the skills, embedded by `build.rs` and served at `skill://time/` |
| `src/mcp/app.rs` | the App resource, its packaged document and the tools linked to it |
| `assets/now.html` | the App's self-contained view and its bridge client |
| `src/server/tasks.rs` | final Task API adapter, the claim-stream consumer and settlement |
| `src/server/` | configuration, HTTP assembly and startup |
| `src/server/registration.rs` | key loading, Hub discovery and registration |
| `migrations/`, `sqlx.toml` | Time's schema: tables, checks, keys, indexes and notification triggers |
| `src/persistence/queries/`, `src/tests/queries/` | production and native fixture statements; the workspace's `.sqlx/` holds their checked metadata |

## Verification

A unit test walks every tool's input and output schema and fails on a description
that holds a code block. Another checks that the embedded skills load and that the
instructions name each skill's address. Schemars copies a type's doc comment into its description, so
compile-fail examples live in module documentation.

`src/registry/tests/knowledge.rs` runs Time on the SDK's in-process mesh over a fresh
database with pgvector, with a synthetic stand-in for Embedding that serves Embedding's
`embed` contract and answers vectors hashed from words and media types, never a
model's: an event is found by its words at once and, after its index Task stored its
vector, by words that are not all in its name; an image query on text events answers
ranked hits; and a search finds only the caller's own events. The conformance check
creates pgvector in `_extensions` before it migrates.

`tests/acceptance.rs` qualifies Time through a live local installation and the Hub:
discovery, tool calls, a schedule Task, future events with resource notifications and
reconciliation after a reconnect, and administration refused to a member and admitted
for an admin. Prepared bearer sources select member and optional admin identities
through named environment variables; they use SDK `StaticBearer`, without private
caller keys or test-owned renewal. The full suite runs in a trusted qualification
runner with both identities. Input regressions inject their environment
lookup and run without a deployment. The schedule Task keeps working long enough that its subscription opens on
a Working status. Its completion and result must then arrive as a pushed status
notification, and the test polls the Task only afterwards. The event test likewise reads
Due only after an update that follows its subscription's opening update.
Native Task controls run two process instances on separate pools of the same test
database. They commit cancellation between completion snapshot selection and
settlement, verify remote and local cancellation, preserve completion and calculation
failure outcomes, and reject unrelated conflicts and settlement by an instance that
does not own the Task. A local-token control checks that shutdown without durable
cancel intent leaves the original Task unfinished without a result. Selected-snapshot
controls stop success publication after owner reads and exercise the reconciliation
dispatch seam against actual retained Task state. A claim control shows that a replica
other than the creator claims a queued Task from the stream. A recovery control runs
Time's own consumer, which claims a schedule Task, reports progress and stalls inside
authority loading behind a test lock. The test then ends the replica's instance lock
session, as a failed network path would, and the kernel reaper removes the instance
before the replica notices, which returns the Task to the queue. The replica starts a
new instance, stops the worker that ran under the reaped one, claims the Task again and
completes it with the output the engine expands directly from the same request, while
its consumer keeps running. A second recovery control stops the first replica's process
and lets another replica complete the Task after recovery. These controls do not
qualify installed cancellation or the restart of an installed process.

App cases read the packaged document through `AppHtml` within the 2 MiB bound and
check its own Content Security Policy and that it names no network origin. Through
the hosted router they find `ui://time/now` in `resources/list` under the App MIME
type with its title, description and icon, read the same document back under that MIME
type, find the App link to that exact URI with `app` visibility on `resolve_time`,
`convert_time` and `expand_schedule` and on no other tool, find the
`io.modelcontextprotocol/ui` extension in `initialize`, read `utcOffsetHoldsUntil` and
`offsetHoldsUntil` from the clock and a zone, and see the server accept the view's listen
for its three resources. Engine cases place `utcOffsetHoldsUntil` at the start of a listed
leap second, at the served instant inside one and nowhere when none is listed, and a
zone's `offsetHoldsUntil` at its next offset change. The document's own cases find the
MCP wake and acknowledgement, the bounded relisten that stops on -32601 and rereads after
each acknowledgement, the monotonic clock and no wall clock or interval timer.
The view's behavior inside a host, its bridge traffic, Tasks and wakes, is qualified
through the Hub's App host.

Local controls qualify fixture and receipt handling, clock classification, touching
and one-nanosecond interval assertions, and incomplete HTTP response tracing. Installed execution,
Task delivery, restart recovery, authority activation and conflict rollback require
their separate qualification.

Unit tests cover leap authority validation, positive-leap projection, RFC/GPS/DTG
equivalence, DST ambiguity, DST-aware schedule expansion, half-open interval algebra,
timeline violations, clock policy, canonical URIs, acquisition configuration, and
archive traversal rejection.
Runtime tests run against `veoveo-fixtures`' PostgreSQL 19 cluster: each test
clones a database with the kernel migrations, applies Time's migrations as
`server_time` and connects two pools as two registration logins. They cover stored
URL/ID admission, SQL isolation and pagination, requested epoch batches and
completion. Administration page cases walk five sources and four acquisitions two at a
time, each record once in its order, and refuse a cursor from another listing.
Completion cases treat `%`, `_` and other characters literally and match only prefixes.
Plan cases explain each next-page, ID completion and due statement under
`enable_seqscan = off` and require an index condition on the cursor, prefix range or due
instant. Their EXPLAIN files repeat the production statements verbatim, which a unit
test checks. The conformance case runs core's database conformance check over every
statement under `src/persistence` and the migrated `time` schema, and fails on any
violation or any exemption that no finding needs.
Retained-metadata cases corrupt bodies through fixture statements, verify
read/collection rejection, check that the schema refuses corrupt columns, preserve
lifecycle columns, and reject acquisition identity changes before writing. Isolated authority tests use separate connections to
qualify retirement, competing pointer updates and exhaustion rollback followed by retry.
Numeric contract cases compare schema bounds with JSON admission at the JSON range's
endpoints, `NanosecondBound` and `TimeSpan` decode their states and refuse values
outside their ranges, and compile-fail examples reject unchecked construction. Native scalar cases reject negative, zero,
truncated and exhausted values without changing rows; competing clock replacements
admit one writer. Window contract cases check JSON admission, read-only bounds and
signed-coordinate extremes. Native interval cases compare all three operations with
half-open membership and check endpoint uncertainty; schedule cases cover horizon
clipping, recurrence limits and foreign authority rejection.
Resolution contract cases check flat wire fields, schema admission and release agreement
inside both output models. Native epoch cases cover offset fractions, authority rejection
and uncertainty preservation, including overflow without epoch mutation.
Active-pointer cases show that the schema refuses pointers with a foreign or missing
release, a wrong family, a wrong version or an inconsistent history, and that SQL
excludes a release that is no longer active before its body decodes. Fixture triggers
change pointer and previous-release fields after the candidate update, proving that the
production transaction rechecks them and rolls back all changes. Lock cases hold an
activation open and show that another activation of the tenant and repairs of its
locked rows wait. Registry cases use copied UTC tzdata and temporary leap files. They
qualify persisted selection on a fresh replica, request-time refresh without
notifications, independent epoch maps, cache reuse, failed-load eviction and recovery,
and eviction on a tenant's authority notification and on reconciliation. Notification
cases subscribe one tenant's hub and show that another tenant's event changes never
reach it. Due cases show that an overdue event becomes due once a process starts,
without a read or a subscription, and that two replicas running the statement and
their loops change each event once. A backlog case shows that one statement changes one
batch of the earliest events and that the loop drains a backlog larger than a batch,
including while two replicas run small batches at once.
A precision case builds a release, an acquisition
and an event from a nanosecond timestamp, reads each back through the database
unchanged, and shows that a direct write of a sub-microsecond timestamp fails.
Permission cases issue access tokens with chosen grants and call every permission
family through the hosted router. The container build and the PostgreSQL fixture
exercise the deployment boundary.

## Identity Declaration Mechanics

Public Time ID declarations use `Id` with Time-owned prefix and lexical admission. String conversion preserves the supplied spelling and the existing schema profile. Temporal numbers, instants, release relationships and cursors keep their own validation contracts.

## Value Admission

Time windows, authority bindings, effective authority pairs and resolution outputs retain their Wire fields through immutable `Checked` storage. Owner checks enforce ordered coordinates and release/dataset agreement. TimeAuthorityReference keeps the explicit redundant release-ID adapter; the temporal engine owns projection calculations.

## Collection Construction

Eight nominal collections share Core's canonical `Page`: sources, acquisitions,
active authorities, calendars, epochs, events, acquired releases and bootstrap
references. Calendar and epoch keys sort by ID ascending and version descending;
events sort by due TAI seconds, nanosecond and unique event ID ascending; acquired
and bootstrap releases sort by release ID ascending. SQL retains separate first and
next statements and applies the current tenant, and for events the owner, on every
page. Event selection also binds state and the admitted principal into cursor scope.
All tokens bind their family, tenant, effective filters and limit and are bounded to
4096 bytes. A token is a seek position, never authority.

These are live keysets, not retained snapshots. Each request sees current admitted
data; unchanged data traverses each selected key once. Concurrent insertion after
the seek position can appear, earlier insertion is outside the remaining walk, and
deletion or state changes can reduce it. Active-pointer replacements retain their
family key and expose the value current on the page that reads it. Runtime and
transport behavior remain ordinary owner tests.
