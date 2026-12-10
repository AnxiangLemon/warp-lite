use diesel::Connection;
use diesel::connection::SimpleConnection;
use diesel::result::QueryResult;
use diesel::sqlite::SqliteConnection;

pub mod model;
pub mod schema;

/// Creates the terminal database schema atomically.
pub fn initialize_schema(conn: &mut SqliteConnection) -> QueryResult<()> {
    conn.transaction(|conn| conn.batch_execute(include_str!("../schema.sql")))
}
