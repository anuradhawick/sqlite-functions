use sqlite_functions::rusqlite::{Connection, Error, Result};
use sqlite_functions_basic::register_functions;

fn connection() -> Result<Connection> {
    let connection = Connection::open_in_memory()?;
    register_functions(&connection)?;
    Ok(connection)
}

#[test]
fn converts_text_to_camel_case() -> Result<()> {
    let connection = connection()?;
    for (input, expected) in [
        ("hello_world", "helloWorld"),
        ("HTTP server", "httpServer"),
        ("déjà vu", "déjàVu"),
        ("", ""),
    ] {
        let actual: String =
            connection.query_row("SELECT to_camel_case(?1)", [input], |row| row.get(0))?;
        assert_eq!(actual, expected);
    }

    let null: Option<String> =
        connection.query_row("SELECT to_camel_case(NULL)", [], |row| row.get(0))?;
    assert_eq!(null, None);
    assert!(matches!(
        connection
            .query_row::<String, _, _>("SELECT to_camel_case(1)", [], |row| row.get(0))
            .expect_err("integer input should fail"),
        Error::SqliteFailure(_, _)
    ));
    Ok(())
}

#[test]
fn hashes_text_and_blobs_with_fixed_vectors() -> Result<()> {
    let connection = connection()?;
    let empty: i64 = connection.query_row("SELECT murmur3_32('')", [], |row| row.get(0))?;
    let hello: i64 = connection.query_row("SELECT murmur3_32('hello')", [], |row| row.get(0))?;
    let blob: i64 =
        connection.query_row("SELECT murmur3_32(x'68656c6c6f')", [], |row| row.get(0))?;
    assert_eq!(empty, 0);
    assert_eq!(hello, 613_153_351);
    assert_eq!(blob, hello);

    let null: Option<i64> =
        connection.query_row("SELECT murmur3_32(NULL)", [], |row| row.get(0))?;
    assert_eq!(null, None);
    assert!(matches!(
        connection
            .query_row::<i64, _, _>("SELECT murmur3_32(1.5)", [], |row| row.get(0))
            .expect_err("real input should fail"),
        Error::SqliteFailure(_, _)
    ));
    Ok(())
}

#[test]
fn capitalizes_and_concatenates_text() -> Result<()> {
    let connection = connection()?;
    connection.execute_batch(
        "CREATE TABLE words(position INTEGER PRIMARY KEY, value TEXT);
         INSERT INTO words(value)
         VALUES ('hello world'), (NULL), ('rust_sqlite'), ('déjà vu');",
    )?;

    let actual: String = connection.query_row(
        "SELECT capital_concat(value)
         FROM (SELECT value FROM words ORDER BY position)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(actual, "HelloWorldRustSqliteDéjàVu");

    let all_null: Option<String> =
        connection.query_row("SELECT capital_concat(NULL)", [], |row| row.get(0))?;
    assert_eq!(all_null, None);

    let empty: Option<String> = connection.query_row(
        "SELECT capital_concat(value) FROM words WHERE FALSE",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(empty, None);
    Ok(())
}

#[test]
fn expression_index_is_used_with_collision_check() -> Result<()> {
    let connection = connection()?;
    connection.execute_batch(
        "CREATE TABLE records(id INTEGER PRIMARY KEY, value TEXT NOT NULL);
         INSERT INTO records(value) VALUES ('Alpha'), ('Beta'), ('Gamma');
         CREATE INDEX records_murmur ON records(murmur3_32(value));",
    )?;

    let value: String = connection.query_row(
        "SELECT value FROM records
         WHERE murmur3_32(value) = murmur3_32(?1) AND value = ?1",
        ["Beta"],
        |row| row.get(0),
    )?;
    assert_eq!(value, "Beta");

    let plan: String = connection.query_row(
        "EXPLAIN QUERY PLAN
         SELECT value FROM records
         WHERE murmur3_32(value) = murmur3_32('Beta') AND value = 'Beta'",
        [],
        |row| row.get(3),
    )?;
    assert!(plan.contains("USING INDEX records_murmur"), "{plan}");
    Ok(())
}
