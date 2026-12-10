# Terminal persistence

Warp Lite opens `terminal.sqlite3` in its application state directory. On first launch it
initializes the terminal schema from [`crates/persistence/schema.sql`](../../../crates/persistence/schema.sql)
in a single SQLite transaction.

The database stores window and pane snapshots, command and terminal block history, projects, and
ignored suggestions. `sqlite.rs` opens the database and reads persisted data.
`sqlite/snapshot.rs` reads and writes window, tab, and pane layouts. `sqlite/writer.rs` handles
queued writes on one background thread.

Update the SQL schema and the matching Diesel declarations in
[`crates/persistence/src/schema.rs`](../../../crates/persistence/src/schema.rs) together.
