use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub id: i64,
    pub username: String,
    pub role: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserAuthRecord {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub device_id: String,
    pub owner_id: Option<i64>,
    pub name: String,
    pub remark: String,
    pub os: String,
    pub access_password: String,
    pub monitors_json: String,
    pub last_ip: String,
    pub last_seen: String,
}

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &str) -> Result<Self, String> {
        if path != ":memory:" {
            if let Some(parent) = Path::new(path).parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent).map_err(|e| format!("创建数据库目录失败: {e}"))?;
                }
            }
        }
        let conn = Connection::open(path).map_err(|e| format!("打开 SQLite 失败: {e}"))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'user',
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS devices (
                device_id TEXT PRIMARY KEY,
                owner_id INTEGER,
                name TEXT NOT NULL,
                remark TEXT NOT NULL DEFAULT '',
                os TEXT NOT NULL DEFAULT 'Windows',
                access_password TEXT NOT NULL DEFAULT '',
                monitors_json TEXT NOT NULL DEFAULT '[]',
                last_ip TEXT NOT NULL DEFAULT '',
                last_seen TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| format!("初始化数据库表结构失败: {e}"))?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn create_user(
        &self,
        username: &str,
        password_hash: &str,
        role: &str,
    ) -> Result<UserRecord, String> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute(
            "INSERT INTO users (username, password_hash, role, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![username, password_hash, role, now],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "用户名已存在".to_string()
            } else {
                format!("创建用户失败: {e}")
            }
        })?;
        let id = conn.last_insert_rowid();
        Ok(UserRecord {
            id,
            username: username.to_string(),
            role: role.to_string(),
            created_at: now,
        })
    }

    pub fn find_user_by_username(&self, username: &str) -> Result<Option<UserAuthRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.query_row(
            "SELECT id, username, password_hash, role FROM users WHERE username = ?1",
            params![username],
            |row| {
                Ok(UserAuthRecord {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    password_hash: row.get(2)?,
                    role: row.get(3)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("查询用户失败: {e}"))
    }

    pub fn update_user_password_hash(&self, user_id: i64, old_hash: &str, new_hash: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2 AND password_hash = ?3", params![new_hash, user_id, old_hash])
            .map_err(|e| format!("更新账户密码哈希失败: {e}"))?;
        Ok(())
    }

    pub fn list_users(&self) -> Result<Vec<UserRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, username, role, created_at FROM users ORDER BY id ASC")
            .map_err(|e| format!("准备查询失败: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(UserRecord {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    role: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })
            .map_err(|e| format!("读取用户列表失败: {e}"))?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item.map_err(|e| format!("解析用户行失败: {e}"))?);
        }
        Ok(out)
    }

    pub fn upsert_device(&self, dev: &DeviceRecord) -> Result<(), String> {
        if dev.owner_id.is_none() {
            return Err("设备必须通过已登录账号登记".to_string());
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let changed = conn.execute(
            "
            INSERT INTO devices (device_id, owner_id, name, remark, os, access_password, monitors_json, last_ip, last_seen)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(device_id) DO UPDATE SET
                owner_id = COALESCE(excluded.owner_id, devices.owner_id),
                name = excluded.name,
                os = excluded.os,
                access_password = '',
                monitors_json = excluded.monitors_json,
                last_ip = excluded.last_ip,
                last_seen = excluded.last_seen
            WHERE devices.owner_id = excluded.owner_id
            ",
            params![
                dev.device_id,
                dev.owner_id,
                dev.name,
                dev.remark,
                dev.os,
                "",
                dev.monitors_json,
                dev.last_ip,
                dev.last_seen
            ],
        )
        .map_err(|e| format!("保存设备失败: {e}"))?;
        if changed != 1 { return Err("设备已归属其他账号或需要重新登记".to_string()); }
        Ok(())
    }

    pub fn get_device(&self, device_id: &str) -> Result<Option<DeviceRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.query_row(
            "SELECT device_id, owner_id, name, remark, os, access_password, monitors_json, last_ip, last_seen FROM devices WHERE device_id = ?1",
            params![device_id],
            |row| {
                Ok(DeviceRecord {
                    device_id: row.get(0)?,
                    owner_id: row.get(1)?,
                    name: row.get(2)?,
                    remark: row.get(3)?,
                    os: row.get(4)?,
                    access_password: row.get(5)?,
                    monitors_json: row.get(6)?,
                    last_ip: row.get(7)?,
                    last_seen: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("查询设备失败: {e}"))
    }

    pub fn list_devices(&self, owner_filter: Option<i64>) -> Result<Vec<DeviceRecord>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        let mut out = Vec::new();
        if let Some(uid) = owner_filter {
            let mut stmt = conn
                .prepare("SELECT device_id, owner_id, name, remark, os, access_password, monitors_json, last_ip, last_seen FROM devices WHERE owner_id = ?1 ORDER BY last_seen DESC")
                .map_err(|e| format!("查询设备失败: {e}"))?;
            let rows = stmt
                .query_map(params![uid], Self::map_device_row)
                .map_err(|e| format!("读取设备失败: {e}"))?;
            for r in rows {
                out.push(r.map_err(|e| format!("解析设备失败: {e}"))?);
            }
        } else {
            let mut stmt = conn
                .prepare("SELECT device_id, owner_id, name, remark, os, access_password, monitors_json, last_ip, last_seen FROM devices ORDER BY last_seen DESC")
                .map_err(|e| format!("查询设备失败: {e}"))?;
            let rows = stmt
                .query_map([], Self::map_device_row)
                .map_err(|e| format!("读取设备失败: {e}"))?;
            for r in rows {
                out.push(r.map_err(|e| format!("解析设备失败: {e}"))?);
            }
        }
        Ok(out)
    }

    pub fn update_device_meta(
        &self,
        device_id: &str,
        remark: Option<&str>,
        access_password: Option<&str>,
        owner_id: Option<i64>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        if let Some(r) = remark {
            conn.execute(
                "UPDATE devices SET remark = ?1 WHERE device_id = ?2",
                params![r, device_id],
            )
            .map_err(|e| format!("更新备注失败: {e}"))?;
        }
        if let Some(pwd) = access_password {
            conn.execute(
                "UPDATE devices SET access_password = ?1 WHERE device_id = ?2",
                params![pwd, device_id],
            )
            .map_err(|e| format!("更新密码失败: {e}"))?;
        }
        if let Some(uid) = owner_id {
            conn.execute(
                "UPDATE devices SET owner_id = ?1 WHERE device_id = ?2",
                params![uid, device_id],
            )
            .map_err(|e| format!("绑定账号失败: {e}"))?;
        }
        Ok(())
    }

    pub fn delete_device(&self, device_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁异常".to_string())?;
        conn.execute("DELETE FROM devices WHERE device_id = ?1", params![device_id])
            .map_err(|e| format!("删除设备失败: {e}"))?;
        Ok(())
    }

    fn map_device_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DeviceRecord> {
        Ok(DeviceRecord {
            device_id: row.get(0)?,
            owner_id: row.get(1)?,
            name: row.get(2)?,
            remark: row.get(3)?,
            os: row.get(4)?,
            access_password: row.get(5)?,
            monitors_json: row.get(6)?,
            last_ip: row.get(7)?,
            last_seen: row.get(8)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_user_and_device_lifecycle() {
        let db = Database::open(":memory:").unwrap();
        let user = db.create_user("admin", "hash123", "admin").unwrap();
        assert_eq!(user.username, "admin");

        let dev = DeviceRecord {
            device_id: "88481234".to_string(),
            owner_id: Some(user.id),
            name: "OFFICE-PC".to_string(),
            remark: "公司主力机".to_string(),
            os: "Windows 11".to_string(),
            access_password: "secret".to_string(),
            monitors_json: r#"[{"id":0,"name":"Display 1","width":2560,"height":1440}]"#.to_string(),
            last_ip: "127.0.0.1".to_string(),
            last_seen: Utc::now().to_rfc3339(),
        };
        db.upsert_device(&dev).unwrap();
        let list = db.list_devices(Some(user.id)).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].remark, "公司主力机");
        // Existing enrollment cannot be overwritten by a different account.
        let other = db.create_user("other", "otherhash", "user").unwrap();
        let mut forged = dev.clone();
        forged.owner_id = Some(other.id);
        assert!(db.upsert_device(&forged).is_err());
        assert_eq!(db.get_device(&dev.device_id).unwrap().unwrap().owner_id, Some(user.id));
        forged.owner_id = None;
        assert!(db.upsert_device(&forged).is_err());
    }
}
