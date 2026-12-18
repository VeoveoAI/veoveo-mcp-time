# Agent Instructions

These rules apply to veoveo-mcp-time.

- The design is in [crates/veoveo-mcp-time/DESIGN.md](crates/veoveo-mcp-time/DESIGN.md). Change it in the
  same change as the code.
- Use upstream runtimes such as PostgreSQL unmodified. Adapt through
  supported configuration.
- Every SQL statement is a `.sql` file run through sqlx's checked `query_file*!`
  macros. Regenerate `.sqlx` with `cargo sqlx prepare` after changing a query or a
  migration; never edit an applied migration.
- SQL names only the `time` schema, and pgvector in the installation's `_extensions`
  schema. Core state, such as Tasks, process instances, usage and audit, comes only
  through the SDK and core's runtime API, and a missing API is reported to its owner
  rather than worked around in SQL. `tests/sql_confinement.rs` checks every query,
  migration and test query with the SDK's `assert_sql_confined`.
- Prefer strong types: typed structs, enums and domain identifiers over raw strings and
  JSON wherever the shape is known.
- Keep test logic in Rust and tool behavior in each tool's own configuration. Do not add
  a task runner or shell scripts that hold test logic.
- Pin exact versions and image digests. When changing a pin, verify the latest stable
  release at its source.
- Docker can run the component checks with `docker build --target check .`. Choose checks
  and platforms to suit the task. The `check`
  and `build` stages keep Cargo's registry, its Git checkouts and the workspace `target/`
  in BuildKit cache mounts, so consecutive checks reuse compiled crates. These caches
  live only in the build host's BuildKit, are built by the operator from our own
  repositories, and are never used by factory builds, which share no writable cache.
- Commit small, coherent changes. Commits carry no AI or tool attribution.
