//! The database of the server.
//!
//! It is one SQLite file in the folder of the server. The schema is the one of BLUEPRINT §5.3.
//!
//! The database is opened for every call. That is not the fastest way, but it is the way that
//! cannot go wrong when the server and the command line use it at the same time: SQLite locks
//! the file itself, and two processes cannot write over each other.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

use rusty_proto::options::PrintOptions;

/// One profile: exactly one printer of the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The identity of the profile.
    pub id: String,
    /// The name the admin gave to the profile.
    pub name: String,
    /// The exact name of the Windows printer behind the profile.
    pub windows_printer: String,
    /// Whether the profile is shown to the clients.
    pub enabled: bool,
    /// The options that a job gets when the client asks for nothing in particular.
    pub defaults: PrintOptions,
    /// When the profile was made.
    pub created_at: String,
}

/// One client that paired with the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    /// The identity of the client.
    pub id: String,
    /// The name the client gave when it paired.
    pub name: String,
    /// The hash of the token of the client.
    pub token_hash: String,
    /// When the client paired.
    pub created_at: String,
    /// When the server heard from the client the last time.
    pub last_seen: Option<String>,
    /// Whether the token of the client was taken away.
    pub revoked: bool,
}

/// Why a call to the database failed.
#[derive(Debug)]
pub enum DbError {
    /// The database file cannot be opened.
    Open(String),
    /// The statement failed.
    Query(String),
    /// The thing that was asked for is not there.
    NotFound(String),
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DbError::Open(why) => write!(f, "the database cannot be opened: {why}"),
            DbError::Query(why) => write!(f, "the database said no: {why}"),
            DbError::NotFound(what) => write!(f, "{what} is not in the database"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<rusqlite::Error> for DbError {
    fn from(error: rusqlite::Error) -> Self {
        DbError::Query(error.to_string())
    }
}

/// The result of a call to the database.
pub type DbResult<T> = Result<T, DbError>;

/// Make an identity that nobody else has.
///
/// It is 16 random bytes in hex. Two servers that are made in the same second on the same
/// machine still get different ones.
pub fn new_id() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    hex::encode(bytes)
}

/// Open the database of the server and make sure the schema is there.
pub fn open(path: &Path) -> DbResult<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| DbError::Open(e.to_string()))?;
    }
    let connection = Connection::open(path).map_err(|e| DbError::Open(e.to_string()))?;
    connection
        .execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| DbError::Open(e.to_string()))?;
    migrate(&connection)?;

    // The identity of the server is made once and then kept. It never changes, so a client
    // can remember the server and know that it is the same one.
    if get_setting(&connection, "server_id")?.is_none() {
        set_setting(&connection, "server_id", &new_id())?;
    }

    Ok(connection)
}

/// Make the tables of BLUEPRINT §5.3.
///
/// The statements are written so that they can be run again on a database that already has
/// them. That is what `CREATE TABLE IF NOT EXISTS` does, and it is the only way to migrate
/// without a tool for it.
pub fn migrate(connection: &Connection) -> DbResult<()> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS profiles (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 windows_printer TEXT NOT NULL,
                 enabled INTEGER NOT NULL DEFAULT 1,
                 defaults_json TEXT,
                 created_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS clients (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 token_hash TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 last_seen TEXT,
                 revoked INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS jobs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 profile_id TEXT NOT NULL,
                 client_id TEXT NOT NULL,
                 doc_name TEXT,
                 format TEXT,
                 bytes INTEGER,
                 options_json TEXT,
                 state TEXT NOT NULL,
                 reason TEXT,
                 spool_path TEXT,
                 created_at TEXT NOT NULL,
                 started_at TEXT,
                 finished_at TEXT
             );
             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS audit (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 ts TEXT NOT NULL,
                 actor TEXT,
                 action TEXT NOT NULL,
                 detail TEXT
             );
             CREATE INDEX IF NOT EXISTS jobs_by_profile ON jobs (profile_id, state);",
        )
        .map_err(|e| DbError::Query(e.to_string()))
}

/// Put a profile in the database.
pub fn insert_profile(connection: &Connection, profile: &Profile) -> DbResult<()> {
    connection
        .execute(
            "INSERT INTO profiles (id, name, windows_printer, enabled, defaults_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                profile.id,
                profile.name,
                profile.windows_printer,
                profile.enabled as i64,
                serde_json::to_string(&profile.defaults).ok(),
                profile.created_at,
            ],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Change a profile.
pub fn update_profile(connection: &Connection, profile: &Profile) -> DbResult<()> {
    let changed = connection
        .execute(
            "UPDATE profiles SET name = ?2, windows_printer = ?3, enabled = ?4,
                    defaults_json = ?5 WHERE id = ?1",
            rusqlite::params![
                profile.id,
                profile.name,
                profile.windows_printer,
                profile.enabled as i64,
                serde_json::to_string(&profile.defaults).ok(),
            ],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    if changed == 0 {
        return Err(DbError::NotFound(format!("the profile '{}'", profile.id)));
    }
    Ok(())
}

/// Take a profile out of the database.
pub fn delete_profile(connection: &Connection, id: &str) -> DbResult<()> {
    let changed = connection
        .execute("DELETE FROM profiles WHERE id = ?1", rusqlite::params![id])
        .map_err(|e| DbError::Query(e.to_string()))?;
    if changed == 0 {
        return Err(DbError::NotFound(format!("the profile '{id}'")));
    }
    Ok(())
}

/// Read one profile.
pub fn get_profile(connection: &Connection, id: &str) -> DbResult<Option<Profile>> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, windows_printer, enabled, defaults_json, created_at
             FROM profiles WHERE id = ?1",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = statement
        .query_row(rusqlite::params![id], row_to_profile)
        .optional()
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(row)
}

/// Read every profile.
pub fn list_profiles(connection: &Connection) -> DbResult<Vec<Profile>> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, windows_printer, enabled, defaults_json, created_at
             FROM profiles ORDER BY created_at, name",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let rows = statement
        .query_map([], row_to_profile)
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| DbError::Query(e.to_string()))?);
    }
    Ok(out)
}

/// Read the profiles that the clients can see.
pub fn list_enabled_profiles(connection: &Connection) -> DbResult<Vec<Profile>> {
    Ok(list_profiles(connection)?
        .into_iter()
        .filter(|p| p.enabled)
        .collect())
}

/// Read a row of the table of the profiles.
fn row_to_profile(row: &rusqlite::Row<'_>) -> rusqlite::Result<Profile> {
    let defaults_json: Option<String> = row.get(4)?;
    let defaults = defaults_json
        .and_then(|text| serde_json::from_str::<PrintOptions>(&text).ok())
        .unwrap_or_default();
    Ok(Profile {
        id: row.get(0)?,
        name: row.get(1)?,
        windows_printer: row.get(2)?,
        enabled: row.get::<_, i64>(3)? != 0,
        defaults,
        created_at: row.get(5)?,
    })
}

/// Put a client in the database.
pub fn insert_client(connection: &Connection, client: &Client) -> DbResult<()> {
    connection
        .execute(
            "INSERT INTO clients (id, name, token_hash, created_at, last_seen, revoked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                client.id,
                client.name,
                client.token_hash,
                client.created_at,
                client.last_seen,
                client.revoked as i64,
            ],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Read one client.
pub fn get_client(connection: &Connection, id: &str) -> DbResult<Option<Client>> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, token_hash, created_at, last_seen, revoked
             FROM clients WHERE id = ?1",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = statement
        .query_row(rusqlite::params![id], row_to_client)
        .optional()
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(row)
}

/// Read every client.
pub fn list_clients(connection: &Connection) -> DbResult<Vec<Client>> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, token_hash, created_at, last_seen, revoked
             FROM clients ORDER BY created_at",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let rows = statement
        .query_map([], row_to_client)
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| DbError::Query(e.to_string()))?);
    }
    Ok(out)
}

/// Read a row of the table of the clients.
fn row_to_client(row: &rusqlite::Row<'_>) -> rusqlite::Result<Client> {
    Ok(Client {
        id: row.get(0)?,
        name: row.get(1)?,
        token_hash: row.get(2)?,
        created_at: row.get(3)?,
        last_seen: row.get(4)?,
        revoked: row.get::<_, i64>(5)? != 0,
    })
}

/// Take the token of a client away.
///
/// The token stops working the moment this is done, because the client that owns it is found by
/// the token and a revoked client is never found.
pub fn revoke_client(connection: &Connection, id: &str) -> DbResult<()> {
    let changed = connection
        .execute(
            "UPDATE clients SET revoked = 1 WHERE id = ?1",
            rusqlite::params![id],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    if changed == 0 {
        return Err(DbError::NotFound(format!("the client '{id}'")));
    }
    Ok(())
}

/// Write down that the server heard from a client.
pub fn touch_client(connection: &Connection, id: &str, when: &str) -> DbResult<()> {
    connection
        .execute(
            "UPDATE clients SET last_seen = ?2 WHERE id = ?1",
            rusqlite::params![id, when],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Read the hash of the token of the client that has it.
pub fn find_client_by_token_hash(connection: &Connection, hash: &str) -> DbResult<Option<Client>> {
    let mut statement = connection
        .prepare(
            "SELECT id, name, token_hash, created_at, last_seen, revoked
             FROM clients WHERE token_hash = ?1",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = statement
        .query_row(rusqlite::params![hash], row_to_client)
        .optional()
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(row)
}

/// Read a setting of the server.
pub fn get_setting(connection: &Connection, key: &str) -> DbResult<Option<String>> {
    let mut statement = connection
        .prepare("SELECT value FROM settings WHERE key = ?1")
        .map_err(|e| DbError::Query(e.to_string()))?;
    let value = statement
        .query_row(rusqlite::params![key], |row| row.get(0))
        .optional()
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(value)
}

/// Write a setting of the server.
pub fn set_setting(connection: &Connection, key: &str, value: &str) -> DbResult<()> {
    connection
        .execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![key, value],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Take a setting of the server away.
pub fn delete_setting(connection: &Connection, key: &str) -> DbResult<()> {
    connection
        .execute(
            "DELETE FROM settings WHERE key = ?1",
            rusqlite::params![key],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Write a line in the book of the server.
pub fn audit(
    connection: &Connection,
    ts: &str,
    actor: &str,
    action: &str,
    detail: &str,
) -> DbResult<()> {
    connection
        .execute(
            "INSERT INTO audit (ts, actor, action, detail) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![ts, actor, action, detail],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Read the lines of the book of the server, the newest first.
pub fn list_audit(
    connection: &Connection,
    limit: u32,
) -> DbResult<Vec<(String, String, String, String)>> {
    let mut statement = connection
        .prepare("SELECT ts, actor, action, detail FROM audit ORDER BY id DESC LIMIT ?1")
        .map_err(|e| DbError::Query(e.to_string()))?;
    let rows = statement
        .query_map(rusqlite::params![limit], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                row.get(2)?,
                row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            ))
        })
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| DbError::Query(e.to_string()))?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Connection {
        let connection = Connection::open_in_memory().expect("the database opens");
        migrate(&connection).expect("the schema is made");
        connection
    }

    fn profile(id: &str) -> Profile {
        Profile {
            id: id.to_string(),
            name: "Kasir".to_string(),
            windows_printer: "EPSON L3210 Series".to_string(),
            enabled: true,
            defaults: PrintOptions::default(),
            created_at: "2026-12-17T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn the_schema_can_be_made_twice() {
        let connection = memory();
        migrate(&connection).expect("the schema is made again");
    }

    #[test]
    fn a_profile_goes_in_and_comes_out() {
        let connection = memory();
        let mut wanted = profile("p1");
        wanted.defaults.copies = 3;
        insert_profile(&connection, &wanted).expect("the profile goes in");

        let got = get_profile(&connection, "p1")
            .expect("the profile is read")
            .expect("the profile is there");
        assert_eq!(got, wanted);
    }

    #[test]
    fn the_defaults_of_a_profile_survive_the_round_trip() {
        let connection = memory();
        let mut wanted = profile("p1");
        wanted.defaults.copies = 7;
        wanted.defaults.sides = rusty_proto::options::PrintSides::DuplexLong;
        insert_profile(&connection, &wanted).expect("the profile goes in");

        let got = get_profile(&connection, "p1")
            .expect("the profile is read")
            .expect("the profile is there");
        assert_eq!(got.defaults.copies, 7);
        assert_eq!(
            got.defaults.sides,
            rusty_proto::options::PrintSides::DuplexLong
        );
    }

    #[test]
    fn only_the_profiles_that_are_enabled_are_shown_to_the_clients() {
        let connection = memory();
        let mut on = profile("p1");
        insert_profile(&connection, &on).expect("the profile goes in");
        on.id = "p2".into();
        on.enabled = false;
        insert_profile(&connection, &on).expect("the profile goes in");

        assert_eq!(list_profiles(&connection).expect("read").len(), 2);
        let enabled = list_enabled_profiles(&connection).expect("read");
        assert_eq!(enabled.len(), 1);
        assert_eq!(enabled[0].id, "p1");
    }

    #[test]
    fn a_profile_that_is_not_there_is_said_out_loud() {
        let connection = memory();
        let answer = delete_profile(&connection, "nope");
        assert!(matches!(answer, Err(DbError::NotFound(_))));
    }

    #[test]
    fn a_client_goes_in_and_comes_out() {
        let connection = memory();
        let client = Client {
            id: "c1".to_string(),
            name: "Kasir PC".to_string(),
            token_hash: "hash".to_string(),
            created_at: "2026-12-17T00:00:00Z".to_string(),
            last_seen: None,
            revoked: false,
        };
        insert_client(&connection, &client).expect("the client goes in");
        let got = get_client(&connection, "c1")
            .expect("read")
            .expect("the client is there");
        assert_eq!(got, client);
    }

    #[test]
    fn a_revoked_client_is_still_in_the_database() {
        let connection = memory();
        let client = Client {
            id: "c1".to_string(),
            name: "Kasir PC".to_string(),
            token_hash: "hash".to_string(),
            created_at: "2026-12-17T00:00:00Z".to_string(),
            last_seen: None,
            revoked: false,
        };
        insert_client(&connection, &client).expect("the client goes in");
        revoke_client(&connection, "c1").expect("the client is revoked");

        let got = get_client(&connection, "c1")
            .expect("read")
            .expect("the client is there");
        assert!(got.revoked, "the client must be marked as revoked");
    }

    #[test]
    fn a_client_is_found_by_the_hash_of_its_token() {
        let connection = memory();
        let client = Client {
            id: "c1".to_string(),
            name: "Kasir PC".to_string(),
            token_hash: "the-hash".to_string(),
            created_at: "2026-12-17T00:00:00Z".to_string(),
            last_seen: None,
            revoked: false,
        };
        insert_client(&connection, &client).expect("the client goes in");
        let got = find_client_by_token_hash(&connection, "the-hash")
            .expect("read")
            .expect("the client is there");
        assert_eq!(got.id, "c1");
        assert!(find_client_by_token_hash(&connection, "other")
            .expect("read")
            .is_none());
    }

    #[test]
    fn a_setting_goes_in_and_comes_out() {
        let connection = memory();
        assert!(get_setting(&connection, "pin").expect("read").is_none());
        set_setting(&connection, "pin", "hashed").expect("write");
        assert_eq!(
            get_setting(&connection, "pin").expect("read").as_deref(),
            Some("hashed")
        );
        set_setting(&connection, "pin", "other").expect("write");
        assert_eq!(
            get_setting(&connection, "pin").expect("read").as_deref(),
            Some("other")
        );
        delete_setting(&connection, "pin").expect("delete");
        assert!(get_setting(&connection, "pin").expect("read").is_none());
    }

    #[test]
    fn the_book_of_the_server_keeps_the_lines() {
        let connection = memory();
        audit(
            &connection,
            "2026-12-17T00:00:00Z",
            "admin",
            "pin.set",
            "1234",
        )
        .expect("write");
        audit(
            &connection,
            "2026-12-17T00:00:01Z",
            "1.2.3.4",
            "pair.fail",
            "",
        )
        .expect("write");
        let lines = list_audit(&connection, 10).expect("read");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].2, "pair.fail", "the newest line comes first");
    }
}
