use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

use crate::error::AppResult;
use crate::models::{Account, Photo};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS accounts (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    email             TEXT    NOT NULL UNIQUE,
    google_account_id TEXT    NOT NULL DEFAULT '',
    access_token      TEXT    NOT NULL,
    refresh_token     TEXT,
    expires_at        INTEGER NOT NULL DEFAULT 0,
    quota_total       INTEGER NOT NULL DEFAULT 0,
    quota_used        INTEGER NOT NULL DEFAULT 0,
    connected_at      INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS photos (
    id             TEXT    PRIMARY KEY,
    source         TEXT    NOT NULL,
    name           TEXT    NOT NULL,
    account_id     INTEGER,
    account_email  TEXT,
    drive_file_id  TEXT,
    local_path     TEXT,
    mime_type      TEXT,
    size           INTEGER NOT NULL DEFAULT 0,
    modified_at    INTEGER NOT NULL DEFAULT 0,
    thumbnail_url  TEXT,
    thumbnail_data TEXT
);

CREATE INDEX IF NOT EXISTS idx_photos_modified ON photos(modified_at DESC);
CREATE INDEX IF NOT EXISTS idx_photos_source   ON photos(source);
CREATE INDEX IF NOT EXISTS idx_photos_account  ON photos(account_id);

CREATE TABLE IF NOT EXISTS backups (
    local_path     TEXT PRIMARY KEY,
    drive_file_id  TEXT NOT NULL,
    account_email  TEXT,
    file_name      TEXT,
    backed_up_at   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT
);
"#;

pub struct Db {
    conn: Mutex<Connection>,
}

fn database_lock_error(operation: &str) -> crate::error::AppError {
    crate::error::AppError::Message(format!(
        "Database lock was poisoned while attempting to {}",
        operation
    ))
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        let conn = Connection::open(path)?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        let db = Db {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("schema migration"))?;
        conn.execute_batch(SCHEMA)?;
        Ok(())
    }

    // ---------------------------------------------------------------- settings

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = match self.conn.lock() {
            Ok(conn) => conn,
            Err(_) => return None,
        };
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get::<_, Option<String>>(0),
        )
        .ok()
        .flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("write setting"))?;
        conn.execute(
            "INSERT INTO settings(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---------------------------------------------------------------- accounts

    pub fn list_accounts(&self) -> AppResult<Vec<Account>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("list accounts"))?;
        let mut stmt = conn.prepare(
            "SELECT id, email, google_account_id, quota_total, quota_used, expires_at, connected_at,
                    CASE WHEN refresh_token IS NOT NULL AND refresh_token != '' THEN 1 ELSE 0 END
             FROM accounts ORDER BY connected_at ASC",
        )?;
        let rows = stmt.query_map([], map_account)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn account_tokens(&self, id: i64) -> AppResult<Option<(String, Option<String>, i64)>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("read account tokens"))?;
        let found = conn
            .query_row(
                "SELECT access_token, refresh_token, expires_at FROM accounts WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()?;
        Ok(found)
    }

    pub fn account_by_email(&self, email: &str) -> AppResult<Option<i64>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("look up account by email"))?;
        let found = conn
            .query_row(
                "SELECT id FROM accounts WHERE email = ?1",
                params![email],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        Ok(found)
    }

    /// Inserts a new account or refreshes the tokens of an existing one.
    pub fn upsert_account(
        &self,
        email: &str,
        google_account_id: &str,
        access_token: &str,
        refresh_token: Option<&str>,
        expires_at: i64,
    ) -> AppResult<i64> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("save account"))?;
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT INTO accounts(email, google_account_id, access_token, refresh_token, expires_at, connected_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(email) DO UPDATE SET
                google_account_id = excluded.google_account_id,
                access_token      = excluded.access_token,
                refresh_token     = COALESCE(excluded.refresh_token, accounts.refresh_token),
                expires_at        = excluded.expires_at",
            params![email, google_account_id, access_token, refresh_token, expires_at, now],
        )?;
        let id: i64 = conn.query_row(
            "SELECT id FROM accounts WHERE email = ?1",
            params![email],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn update_tokens(&self, id: i64, access: &str, refresh: Option<&str>, expires_at: i64) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("update account tokens"))?;
        conn.execute(
            "UPDATE accounts
             SET access_token = ?2,
                 refresh_token = COALESCE(?3, refresh_token),
                 expires_at = ?4
             WHERE id = ?1",
            params![id, access, refresh, expires_at],
        )?;
        Ok(())
    }

    pub fn update_quota(&self, id: i64, total: i64, used: i64) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("update account quota"))?;
        conn.execute(
            "UPDATE accounts SET quota_total = ?2, quota_used = ?3 WHERE id = ?1",
            params![id, total, used],
        )?;
        Ok(())
    }

    pub fn delete_account(&self, id: i64) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("delete account"))?;
        conn.execute("DELETE FROM photos WHERE account_id = ?1", params![id])?;
        conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ------------------------------------------------------------------ photos

    pub fn list_photos(&self) -> AppResult<Vec<Photo>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("list photos"))?;
        let mut stmt = conn.prepare(
            "SELECT id, source, name, account_id, account_email, drive_file_id, local_path,
                    mime_type, size, modified_at, thumbnail_url, thumbnail_data
             FROM photos ORDER BY modified_at DESC",
        )?;
        let rows = stmt.query_map([], map_photo)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_photos(&self, photos: &[Photo]) -> AppResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("save photos"))?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO photos(id, source, name, account_id, account_email, drive_file_id, local_path,
                                   mime_type, size, modified_at, thumbnail_url, thumbnail_data)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                 ON CONFLICT(id) DO UPDATE SET
                    name           = excluded.name,
                    mime_type      = excluded.mime_type,
                    size           = excluded.size,
                    modified_at    = excluded.modified_at,
                    thumbnail_url  = excluded.thumbnail_url,
                    thumbnail_data = excluded.thumbnail_data",
            )?;
            for p in photos {
                stmt.execute(params![
                    p.id,
                    p.source,
                    p.name,
                    p.account_id,
                    p.account_email,
                    p.drive_file_id,
                    p.local_path,
                    p.mime_type,
                    p.size,
                    p.modified_at,
                    p.thumbnail_url,
                    p.thumbnail_data,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_photos(&self, ids: &[String]) -> AppResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("delete photos"))?;
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare("DELETE FROM photos WHERE id = ?1")?;
            for id in ids {
                stmt.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_photos_of_account(&self, account_id: i64) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("delete account photos"))?;
        conn.execute("DELETE FROM photos WHERE account_id = ?1", params![account_id])?;
        Ok(())
    }

    // ----------------------------------------------------------------- backups

    pub fn backup_for(&self, local_path: &str) -> AppResult<Option<(String, Option<String>)>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("look up backup record"))?;
        let found = conn
            .query_row(
                "SELECT drive_file_id, account_email FROM backups WHERE local_path = ?1",
                params![local_path],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
            )
            .optional()?;
        Ok(found)
    }

    pub fn record_backup(
        &self,
        local_path: &str,
        drive_file_id: &str,
        account_email: &str,
        file_name: &str,
    ) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("save backup record"))?;
        conn.execute(
            "INSERT INTO backups(local_path, drive_file_id, account_email, file_name, backed_up_at)
             VALUES(?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(local_path) DO UPDATE SET
                drive_file_id = excluded.drive_file_id,
                account_email = excluded.account_email,
                backed_up_at  = excluded.backed_up_at",
            params![
                local_path,
                drive_file_id,
                account_email,
                file_name,
                chrono::Utc::now().timestamp()
            ],
        )?;
        Ok(())
    }

    pub fn remove_backup(&self, local_path: &str) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("remove backup record"))?;
        conn.execute("DELETE FROM backups WHERE local_path = ?1", params![local_path])?;
        Ok(())
    }

    pub fn backup_count(&self) -> AppResult<usize> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| database_lock_error("count backup records"))?;
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM backups", [], |row| row.get(0))?;
        Ok(n as usize)
    }
}

fn map_account(row: &rusqlite::Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        email: row.get(1)?,
        google_account_id: row.get(2)?,
        quota_total: row.get(3)?,
        quota_used: row.get(4)?,
        expires_at: row.get(5)?,
        connected_at: row.get(6)?,
        renewable: row.get::<_, i64>(7)? == 1,
    })
}

fn map_photo(row: &rusqlite::Row<'_>) -> rusqlite::Result<Photo> {
    Ok(Photo {
        id: row.get(0)?,
        source: row.get(1)?,
        name: row.get(2)?,
        account_id: row.get(3)?,
        account_email: row.get(4)?,
        drive_file_id: row.get(5)?,
        local_path: row.get(6)?,
        mime_type: row.get(7)?,
        size: row.get(8)?,
        modified_at: row.get(9)?,
        thumbnail_url: row.get(10)?,
        thumbnail_data: row.get(11)?,
        width: None,
        height: None,
    })
}
