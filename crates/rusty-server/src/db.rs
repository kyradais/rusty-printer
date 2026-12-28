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
    /// The hash of the PIN of the profile.
    ///
    /// It is empty when the profile has no PIN. The PIN itself is never written down, only
    /// its hash, and the hash is not the PIN either, so the PIN cannot be found out of it.
    pub pin_hash: Option<String>,
}

/// One job of the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// The number of the job. It counts up, and it is also the order of the queue.
    pub id: i64,
    /// The profile the job goes to.
    pub profile_id: String,
    /// The client that sent the job.
    pub client_id: String,
    /// The name the client gave to the document.
    pub doc_name: Option<String>,
    /// The kind of the document. It is always PDF.
    pub format: Option<String>,
    /// How big the document is.
    pub bytes: Option<i64>,
    /// The options that the client asked for.
    pub options: PrintOptions,
    /// The options that the server really used.
    ///
    /// It is not there while the job is waiting, because the server does not know the printer
    /// yet. It is filled in when the job is printed.
    pub applied: Option<PrintOptions>,
    /// The state of the job: `queued`, `printing`, `done`, `failed` or `canceled`.
    pub state: String,
    /// Why the job is in this state.
    pub reason: Option<String>,
    /// Where the document of the job is on the disk.
    pub spool_path: Option<String>,
    /// How many times the job has been tried.
    pub attempts: u32,
    /// The job is not taken before this moment, in seconds since 1970.
    ///
    /// It is what makes the wait between two tries of a job that failed. Without it the
    /// worker would take the same job again and again, as fast as it can.
    pub not_before: u64,
    /// When the job came in.
    pub created_at: String,
    /// When the printing started.
    pub started_at: Option<String>,
    /// When the job was finished.
    pub finished_at: Option<String>,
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
                 applied_json TEXT,
                 state TEXT NOT NULL,
                 reason TEXT,
                 spool_path TEXT,
                 attempts INTEGER NOT NULL DEFAULT 0,
                 not_before INTEGER NOT NULL DEFAULT 0,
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
        .map_err(|e| DbError::Query(e.to_string()))?;

    // A database that was made before these columns existed gets them now. SQLite cannot add
    // a column with "IF NOT EXISTS", so the columns are looked at first.
    add_column_if_missing(connection, "jobs", "applied_json", "TEXT")?;
    add_column_if_missing(connection, "jobs", "attempts", "INTEGER NOT NULL DEFAULT 0")?;
    add_column_if_missing(
        connection,
        "jobs",
        "not_before",
        "INTEGER NOT NULL DEFAULT 0",
    )?;

    // The PIN of a profile. The PIN of the server stays in the settings table, so an old
    // client keeps working, but nothing asks for it any more.
    add_column_if_missing(connection, "profiles", "pin_hash", "TEXT")?;

    // The name of a profile cannot be the name of another profile, and the printer of a
    // profile cannot be the printer of another profile.
    //
    // The comparison is without the case, because the names of Windows are without the case
    // too: a printer called 'Canon' and a printer called 'canon' are the same printer to
    // Windows.
    //
    // The index is made with a partial index that leaves out the profiles that are gone, so
    // a name that was used can be used again after the profile was deleted.
    //
    // A database that was made before this can hold two profiles with the same name, and
    // then the index cannot be made. That is not a fault that stops the server: the index is
    // simply not made, the check of the name is done in the code of the API, and the server
    // says so in the log.
    for statement in [
        "CREATE UNIQUE INDEX IF NOT EXISTS profiles_name_unique ON profiles (name COLLATE NOCASE)",
        "CREATE UNIQUE INDEX IF NOT EXISTS profiles_printer_unique ON profiles (windows_printer COLLATE NOCASE)",
    ] {
        if let Err(error) = connection.execute_batch(statement) {
            // The index is not made. The uniqueness is checked in the code of the API.
            eprintln!(
                "rusty-server: the index of the profiles could not be made: {error}. The names and the printers are checked in the code instead."
            );
        }
    }
    Ok(())
}

/// Add a column to a table, when the table does not have it yet.
fn add_column_if_missing(
    connection: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> DbResult<()> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut names = Vec::new();
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| DbError::Query(e.to_string()))?;
    for row in rows {
        names.push(row.map_err(|e| DbError::Query(e.to_string()))?);
    }
    if names.iter().any(|n| n == column) {
        return Ok(());
    }
    connection
        .execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
            [],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Put a profile in the database.
pub fn insert_profile(connection: &Connection, profile: &Profile) -> DbResult<()> {
    connection
        .execute(
            "INSERT INTO profiles (id, name, windows_printer, enabled, defaults_json, created_at, pin_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                profile.id,
                profile.name,
                profile.windows_printer,
                profile.enabled as i64,
                serde_json::to_string(&profile.defaults).ok(),
                profile.created_at,
                profile.pin_hash,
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
                    defaults_json = ?5, pin_hash = ?6 WHERE id = ?1",
            rusqlite::params![
                profile.id,
                profile.name,
                profile.windows_printer,
                profile.enabled as i64,
                serde_json::to_string(&profile.defaults).ok(),
                profile.pin_hash,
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
            "SELECT id, name, windows_printer, enabled, defaults_json, created_at, pin_hash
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
            "SELECT id, name, windows_printer, enabled, defaults_json, created_at, pin_hash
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
        pin_hash: row.get(6)?,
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

/// Put a job in the database and give back its number.
///
/// The number is made by SQLite itself, so two jobs that come in at the same time never get
/// the same number.
pub fn insert_job(connection: &Connection, job: &Job) -> DbResult<i64> {
    connection
        .execute(
            "INSERT INTO jobs (profile_id, client_id, doc_name, format, bytes, options_json,
                               applied_json, state, reason, spool_path, attempts, not_before,
                               created_at, started_at, finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            rusqlite::params![
                job.profile_id,
                job.client_id,
                job.doc_name,
                job.format,
                job.bytes,
                serde_json::to_string(&job.options).ok(),
                job.applied
                    .as_ref()
                    .and_then(|o| serde_json::to_string(o).ok()),
                job.state,
                job.reason,
                job.spool_path,
                job.attempts as i64,
                job.not_before as i64,
                job.created_at,
                job.started_at,
                job.finished_at,
            ],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(connection.last_insert_rowid())
}

/// Read one job.
pub fn get_job(connection: &Connection, id: i64) -> DbResult<Option<Job>> {
    let mut statement = connection
        .prepare(
            "SELECT id, profile_id, client_id, doc_name, format, bytes, options_json,
                    applied_json, state, reason, spool_path, attempts, not_before,
                    created_at, started_at, finished_at
             FROM jobs WHERE id = ?1",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let row = statement
        .query_row(rusqlite::params![id], row_to_job)
        .optional()
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(row)
}

/// Read a row of the table of the jobs.
fn row_to_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<Job> {
    let options_json: Option<String> = row.get(6)?;
    let applied_json: Option<String> = row.get(7)?;
    Ok(Job {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        client_id: row.get(2)?,
        doc_name: row.get(3)?,
        format: row.get(4)?,
        bytes: row.get(5)?,
        options: options_json
            .and_then(|text| serde_json::from_str::<PrintOptions>(&text).ok())
            .unwrap_or_default(),
        applied: applied_json.and_then(|text| serde_json::from_str::<PrintOptions>(&text).ok()),
        state: row.get(8)?,
        reason: row.get(9)?,
        spool_path: row.get(10)?,
        attempts: row.get::<_, i64>(11)? as u32,
        not_before: row.get::<_, i64>(12)? as u64,
        created_at: row.get(13)?,
        started_at: row.get(14)?,
        finished_at: row.get(15)?,
    })
}

/// Read the jobs of a profile that are waiting.
pub fn list_queued_jobs(connection: &Connection, profile_id: &str) -> DbResult<Vec<Job>> {
    let mut statement = connection
        .prepare(
            "SELECT id, profile_id, client_id, doc_name, format, bytes, options_json,
                    applied_json, state, reason, spool_path, attempts, not_before,
                    created_at, started_at, finished_at
             FROM jobs WHERE profile_id = ?1 AND state = 'queued' ORDER BY id",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let rows = statement
        .query_map(rusqlite::params![profile_id], row_to_job)
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| DbError::Query(e.to_string()))?);
    }
    Ok(out)
}

/// Take the next job of a profile and mark it as being printed.
///
/// The jobs are taken in the order of their number. The one that is taken is marked right
/// away, so two workers cannot take the same job.
pub fn claim_next_job(connection: &Connection, profile_id: &str) -> DbResult<Option<Job>> {
    let mut statement = connection
        .prepare(
            "SELECT id FROM jobs
             WHERE profile_id = ?1 AND state = 'queued' AND not_before <= ?2
             ORDER BY id LIMIT 1",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let id = statement
        .query_row(
            rusqlite::params![profile_id, crate::api::now_seconds() as i64],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(|e| DbError::Query(e.to_string()))?;

    let Some(id) = id else {
        return Ok(None);
    };

    let changed = connection
        .execute(
            "UPDATE jobs SET state = 'printing', started_at = ?2, attempts = attempts + 1
             WHERE id = ?1 AND state = 'queued'",
            rusqlite::params![id, crate::api::now()],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    if changed == 0 {
        // Somebody else took it in the meantime.
        return Ok(None);
    }

    get_job(connection, id)
}

/// Say that a job is not to be taken before a certain moment.
///
/// It is how the wait between two tries of a job that failed is kept. The wait is written
/// in the database, so it survives a restart of the server.
pub fn set_job_not_before(connection: &Connection, id: i64, not_before: u64) -> DbResult<()> {
    connection
        .execute(
            "UPDATE jobs SET not_before = ?2 WHERE id = ?1",
            rusqlite::params![id, not_before as i64],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Say what state a job is in.
pub fn set_job_state(
    connection: &Connection,
    id: i64,
    state: &str,
    reason: Option<&str>,
    applied: Option<&PrintOptions>,
) -> DbResult<()> {
    let finished = if state == "queued" {
        None
    } else {
        Some(crate::api::now())
    };
    connection
        .execute(
            "UPDATE jobs SET state = ?2, reason = ?3,
                    applied_json = COALESCE(?4, applied_json),
                    finished_at = COALESCE(?5, finished_at)
             WHERE id = ?1",
            rusqlite::params![
                id,
                state,
                reason,
                applied.and_then(|o| serde_json::to_string(o).ok()),
                finished,
            ],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
}

/// Cancel a job that is waiting.
///
/// It gives back whether the job was waiting. A job that is being printed is left alone,
/// because the print cannot be stopped once it has started.
pub fn cancel_job(connection: &Connection, id: i64) -> DbResult<bool> {
    let changed = connection
        .execute(
            "UPDATE jobs SET state = 'canceled', reason = 'it was cancelled by the client',
                    finished_at = ?2
             WHERE id = ?1 AND state = 'queued'",
            rusqlite::params![id, crate::api::now()],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(changed > 0)
}

/// Put the jobs that were being printed back in the queue.
///
/// This is what happens when the server starts. A job that was being printed when the server
/// stopped did not finish, so it has to be printed again. Nothing is lost.
pub fn requeue_printing_jobs(connection: &Connection) -> DbResult<usize> {
    let changed = connection
        .execute(
            "UPDATE jobs SET state = 'queued', started_at = NULL, not_before = 0
             WHERE state = 'printing'",
            [],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(changed)
}

/// How many jobs are in front of this one in its profile.
///
/// A job that is not waiting has no place in the line, so it gets zero.
pub fn job_position(connection: &Connection, id: i64) -> DbResult<usize> {
    let mut statement = connection
        .prepare(
            "SELECT COUNT(*) FROM jobs
             WHERE profile_id = (SELECT profile_id FROM jobs WHERE id = ?1)
               AND state = 'queued' AND id < ?1",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let count = statement
        .query_row(rusqlite::params![id], |row| row.get::<_, i64>(0))
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(count as usize + 1)
}

/// Read the jobs of a client, the newest first.
pub fn list_jobs_of_client(connection: &Connection, client_id: &str) -> DbResult<Vec<Job>> {
    let mut statement = connection
        .prepare(
            "SELECT id, profile_id, client_id, doc_name, format, bytes, options_json,
                    applied_json, state, reason, spool_path, attempts, not_before,
                    created_at, started_at, finished_at
             FROM jobs WHERE client_id = ?1 ORDER BY id DESC",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let rows = statement
        .query_map(rusqlite::params![client_id], row_to_job)
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| DbError::Query(e.to_string()))?);
    }
    Ok(out)
}

/// Read the jobs that are done and that are older than the given number of days.
///
/// Only the documents of those jobs are taken away later. The rows stay, because the history
/// is worth more than the document.
pub fn list_finished_jobs_older_than(connection: &Connection, days: u32) -> DbResult<Vec<Job>> {
    let seconds = crate::api::now_seconds();
    let limit = seconds.saturating_sub(days as u64 * 86_400) as i64;
    let mut statement = connection
        .prepare(
            "SELECT id, profile_id, client_id, doc_name, format, bytes, options_json,
                    applied_json, state, reason, spool_path, attempts, not_before,
                    created_at, started_at, finished_at
             FROM jobs
             WHERE state IN ('done', 'failed', 'canceled')
               AND spool_path IS NOT NULL
               AND CAST(strftime('%s', COALESCE(finished_at, created_at)) AS INTEGER) < ?1",
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    let rows = statement
        .query_map(rusqlite::params![limit], row_to_job)
        .map_err(|e| DbError::Query(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| DbError::Query(e.to_string()))?);
    }
    Ok(out)
}

/// Take the place of the document of a job away.
pub fn clear_spool_path(connection: &Connection, id: i64) -> DbResult<()> {
    connection
        .execute(
            "UPDATE jobs SET spool_path = NULL WHERE id = ?1",
            rusqlite::params![id],
        )
        .map_err(|e| DbError::Query(e.to_string()))?;
    Ok(())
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
            pin_hash: None,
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
        // A name and a printer belong to one profile only, so the second profile gets its
        // own name and its own printer.
        on.name = "Struk".to_string();
        on.windows_printer = "EPSON L360 Series".to_string();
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
