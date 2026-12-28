use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{any::{install_default_drivers, AnyPoolOptions, AnyRow}, Any, AnyPool, Row, Transaction};
use std::{fs, path::{Path, PathBuf}, time::Duration};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserRecord { pub id:i64,pub username:String,pub role:String,pub created_at:String,pub auth_epoch:i64 }
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserAuthRecord { pub id:i64,pub username:String,pub password_hash:String,pub role:String,pub auth_epoch:i64 }
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub device_id:String,pub owner_id:Option<i64>,pub name:String,pub remark:String,pub os:String,
    pub access_password:String,pub monitors_json:String,pub last_ip:String,pub last_seen:String,
}

/// A host-only authorization record. Contains only a digest of the opaque secret, never the secret.
/// Deliberately not Debug or Serializable; must never enter admin/list/API output or logs.
#[derive(Clone, PartialEq, Eq)]
pub struct HostGrantRecord {
    pub device_id:String, pub owner_id:i64, pub auth_epoch:i64, pub grant_id:String,
    pub token_hash:String, pub generation:String, pub expires_at:i64,
}

// Do not derive Debug for database credentials or unredacted snapshots.
#[derive(Clone)]
pub struct Database { pool:AnyPool, kind:DbKind }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DbKind {Sqlite,Postgres,MySql}
impl DbKind {
    pub fn as_str(self)->&'static str{match self{Self::Sqlite=>"sqlite",Self::Postgres=>"postgres",Self::MySql=>"mysql"}}
    fn from_scheme(s:&str)->Option<Self>{match s{"sqlite"=>Some(Self::Sqlite),"postgres"|"postgresql"=>Some(Self::Postgres),"mysql"=>Some(Self::MySql),_=>None}}
}
// Snapshots are used only in-process during a maintenance migration; never serialize them to HTTP.
#[derive(PartialEq,Eq)]
struct Snapshot { users:Vec<(UserRecord,String)>, devices:Vec<DeviceRecord>, audit:Vec<AuditRecord>, host_grants:Vec<HostGrantRecord> }
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
pub struct AuditRecord {pub id:i64,pub actor_id:i64,pub action:String,pub target:String,pub session_id:String,pub created_at:String}
#[derive(Debug,Clone,Serialize,PartialEq,Eq)]
pub struct MigrationReport {pub source:String,pub target:String,pub users:usize,pub devices:usize,pub audit_events:usize,pub host_grants:usize,pub verified:bool}
fn failure(msg:&'static str)->impl FnOnce(sqlx::Error)->String{move |_|msg.to_owned()}

fn sqlite_url(path:&str)->Result<String,String>{
    if path==":memory:"{return Ok("sqlite::memory:".into())}
    let p=Path::new(path);
    if let Some(parent)=p.parent().filter(|p|!p.as_os_str().is_empty()){
        fs::create_dir_all(parent).map_err(|_|"创建 SQLite 目录失败".to_string())?;
    }
    let absolute=if p.is_absolute(){p.to_path_buf()}else{std::env::current_dir().map_err(|_|"无法确定数据库目录".to_string())?.join(p)};
    let url=Url::from_file_path(&absolute).map_err(|_|"SQLite 路径无效".to_string())?;
    Ok(format!("sqlite://{}?mode=rwc",url.path()))
}
/// External DSNs are read from a locally provisioned private profile, not from web requests.
pub fn profile_name_valid(name:&str)->bool {
    !name.is_empty()&&name.len()<=48&&name.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')
}
pub fn profiles_dir()->PathBuf {
    std::env::var_os("UULINK_DB_PROFILE_DIR").map(PathBuf::from).unwrap_or_else(||PathBuf::from("data/db-profiles"))
}
pub fn available_profiles()->Vec<(String,String)>{
    let mut out=Vec::new();
    if let Ok(entries)=fs::read_dir(profiles_dir()){
        for e in entries.flatten().take(200){
            let p=e.path();
            if p.extension().and_then(|v|v.to_str())!=Some("dsn"){continue}
            if let Some(name)=p.file_stem().and_then(|v|v.to_str()){
                if let Ok((kind,_dsn))=read_profile(name){out.push((name.to_owned(),kind.as_str().to_owned()))}
            }
        }
    }out.sort();out
}
pub fn read_profile(name:&str)->Result<(DbKind,String),String>{
    if !profile_name_valid(name){return Err("数据库配置名称无效".into())}
    let p=profiles_dir().join(format!("{name}.dsn"));
    let meta=fs::symlink_metadata(&p).map_err(|_|"本机数据库配置文件不存在".to_string())?;
    if !meta.is_file()||meta.len()>4096{return Err("数据库配置文件必须是普通私有文件".into())}
    #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;if meta.permissions().mode()&0o077!=0{return Err("数据库配置必须为仅属主可读写（0600）".into())}}
    let dsn=fs::read_to_string(p).map_err(|_|"读取数据库配置失败".to_string())?.trim().to_owned();
    let url=Url::parse(&dsn).map_err(|_|"数据库配置格式错误".to_string())?;
    let kind=DbKind::from_scheme(url.scheme()).filter(|k|*k!=DbKind::Sqlite).ok_or_else(||"仅支持 PostgreSQL 或 MySQL 配置文件".to_string())?;
    let h=url.host_str().ok_or_else(||"数据库主机缺失".to_string())?;
    if url.path().trim_matches('/').is_empty(){return Err("必须指定独立的目标数据库".into())}
    let local=matches!(h,"localhost"|"127.0.0.1"|"[::1]"|"::1");
    if !local {
        let key=if kind==DbKind::Postgres{"sslmode"}else{"ssl-mode"};
        let vals:Vec<_>=url.query_pairs().filter(|(k,_)|k==key).map(|(_,v)|v.into_owned()).collect();
        let secure=vals.len()==1 && if kind==DbKind::Postgres {vals[0]=="verify-full"} else {vals[0].eq_ignore_ascii_case("VERIFY_IDENTITY")};
        if !secure {return Err("远程数据库必须配置可验证服务器身份的 TLS".into())}
    }
    Ok((kind,dsn))
}

impl Database {
    pub async fn open(path:&str)->Result<Self,String>{
        Self::connect(DbKind::Sqlite,&sqlite_url(path)?).await
    }
    pub async fn profile(name:&str)->Result<Self,String>{
        let (kind,dsn)=read_profile(name)?;Self::connect(kind,&dsn).await
    }
    pub async fn connect(kind:DbKind,dsn:&str)->Result<Self,String>{
        install_default_drivers();
        let pool=AnyPoolOptions::new().max_connections(if kind==DbKind::Sqlite{1}else{8})
            .acquire_timeout(Duration::from_secs(8)).connect(dsn).await.map_err(failure("连接数据库失败，请检查本地配置、网络及 TLS"))?;
        let db=Self{pool,kind};db.ensure_schema().await?;Ok(db)
    }
    pub fn kind(&self)->DbKind{self.kind}
    pub async fn verified_sqlite_backup(&self,path:&Path)->Result<(),String>{
        if self.kind!=DbKind::Sqlite||path.exists(){return Err("SQLite 备份目标必须是尚未存在的新文件".into())}
        let name=path.to_str().ok_or_else(||"备份路径无效".to_string())?;
        sqlx::query("VACUUM INTO ?").bind(name).execute(&self.pool).await.map_err(failure("SQLite 一致性备份失败"))?;
        #[cfg(unix)]{use std::os::unix::fs::PermissionsExt;fs::set_permissions(path,fs::Permissions::from_mode(0o600)).map_err(|_|"备份权限设置失败".to_string())?;}
        let backup=Database::open(name).await?;
        if backup.snapshot().await?!=self.snapshot().await?{return Err("SQLite 备份数据校验失败，未切换".into())}
        Ok(())
    }
    fn sql(&self,template:&str)->String {
        if self.kind!=DbKind::Postgres{return template.to_string()}
        let mut n=0usize;let mut s=String::with_capacity(template.len()+16);
        // Only static application-owned query templates are accepted here.
        for ch in template.chars(){if ch=='?' {n+=1;s.push('$');s.push_str(&n.to_string());}else{s.push(ch)}}s
    }
    async fn ensure_schema(&self)->Result<(),String>{
        let (u,d)=match self.kind{
            DbKind::Sqlite=>(
                "CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY AUTOINCREMENT, username TEXT NOT NULL UNIQUE,password_hash TEXT NOT NULL,role TEXT NOT NULL DEFAULT 'user',created_at TEXT NOT NULL,auth_epoch BIGINT NOT NULL DEFAULT 0)",
                "CREATE TABLE IF NOT EXISTS devices(device_id TEXT PRIMARY KEY,owner_id INTEGER,name TEXT NOT NULL,remark TEXT NOT NULL DEFAULT '',os TEXT NOT NULL DEFAULT 'Windows',access_password TEXT NOT NULL DEFAULT '',monitors_json TEXT NOT NULL DEFAULT '[]',last_ip TEXT NOT NULL DEFAULT '',last_seen TEXT NOT NULL)"),
            DbKind::Postgres=>(
                "CREATE TABLE IF NOT EXISTS users(id BIGSERIAL PRIMARY KEY,username VARCHAR(191) UNIQUE NOT NULL,password_hash TEXT NOT NULL,role VARCHAR(32) NOT NULL,created_at TEXT NOT NULL,auth_epoch BIGINT NOT NULL DEFAULT 0)",
                "CREATE TABLE IF NOT EXISTS devices(device_id VARCHAR(191) PRIMARY KEY,owner_id BIGINT,name TEXT NOT NULL,remark TEXT NOT NULL,os TEXT NOT NULL,access_password TEXT NOT NULL,monitors_json TEXT NOT NULL,last_ip TEXT NOT NULL,last_seen TEXT NOT NULL)"),
            DbKind::MySql=>(
                "CREATE TABLE IF NOT EXISTS users(id BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,username VARCHAR(191) COLLATE utf8mb4_bin UNIQUE NOT NULL,password_hash TEXT NOT NULL,role VARCHAR(32) NOT NULL,created_at TEXT NOT NULL,auth_epoch BIGINT NOT NULL DEFAULT 0) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
                "CREATE TABLE IF NOT EXISTS devices(device_id VARCHAR(191) COLLATE utf8mb4_bin PRIMARY KEY,owner_id BIGINT NULL,name TEXT NOT NULL,remark TEXT NOT NULL,os TEXT NOT NULL,access_password TEXT NOT NULL,monitors_json LONGTEXT NOT NULL,last_ip TEXT NOT NULL,last_seen TEXT NOT NULL) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4"),
        };
        if self.kind==DbKind::Sqlite{
            sqlx::query("PRAGMA journal_mode=WAL").execute(&self.pool).await.map_err(failure("SQLite WAL 配置失败"))?;
            sqlx::query("PRAGMA synchronous=NORMAL").execute(&self.pool).await.map_err(failure("SQLite 同步配置失败"))?;
        }
        sqlx::query(u).execute(&self.pool).await.map_err(failure("用户表初始化失败"))?;
        sqlx::query(d).execute(&self.pool).await.map_err(failure("设备表初始化失败"))?;
        let grants=match self.kind{
            DbKind::Sqlite=>"CREATE TABLE IF NOT EXISTS host_grants(device_id VARCHAR(191) PRIMARY KEY,owner_id BIGINT NOT NULL,auth_epoch BIGINT NOT NULL,grant_id VARCHAR(36) NOT NULL UNIQUE,token_hash VARCHAR(64) NOT NULL UNIQUE,generation VARCHAR(32) NOT NULL,expires_at BIGINT NOT NULL)",
            DbKind::Postgres=>"CREATE TABLE IF NOT EXISTS host_grants(device_id VARCHAR(191) PRIMARY KEY,owner_id BIGINT NOT NULL,auth_epoch BIGINT NOT NULL,grant_id VARCHAR(36) NOT NULL UNIQUE,token_hash VARCHAR(64) NOT NULL UNIQUE,generation VARCHAR(32) NOT NULL,expires_at BIGINT NOT NULL)",
            DbKind::MySql=>"CREATE TABLE IF NOT EXISTS host_grants(device_id VARCHAR(191) COLLATE utf8mb4_bin PRIMARY KEY,owner_id BIGINT NOT NULL,auth_epoch BIGINT NOT NULL,grant_id VARCHAR(36) NOT NULL UNIQUE,token_hash VARCHAR(64) NOT NULL UNIQUE,generation VARCHAR(32) NOT NULL,expires_at BIGINT NOT NULL) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
        };
        sqlx::query(grants).execute(&self.pool).await.map_err(failure("设备授权表初始化失败"))?;
        let audit=match self.kind{
            DbKind::Sqlite=>"CREATE TABLE IF NOT EXISTS audit_events(id INTEGER PRIMARY KEY AUTOINCREMENT,actor_id BIGINT NOT NULL,action VARCHAR(48) NOT NULL,target VARCHAR(191) NOT NULL,session_id VARCHAR(36) NOT NULL,created_at VARCHAR(40) NOT NULL)",
            DbKind::Postgres=>"CREATE TABLE IF NOT EXISTS audit_events(id BIGSERIAL PRIMARY KEY,actor_id BIGINT NOT NULL,action VARCHAR(48) NOT NULL,target VARCHAR(191) NOT NULL,session_id VARCHAR(36) NOT NULL,created_at VARCHAR(40) NOT NULL)",
            DbKind::MySql=>"CREATE TABLE IF NOT EXISTS audit_events(id BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,actor_id BIGINT NOT NULL,action VARCHAR(48) NOT NULL,target VARCHAR(191) NOT NULL,session_id VARCHAR(36) NOT NULL,created_at VARCHAR(40) NOT NULL) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4",
        };
        sqlx::query(audit).execute(&self.pool).await.map_err(failure("审计表初始化失败"))?;
        // Existing 0.4.0 databases gain a persisted account revocation counter.
        if sqlx::query("SELECT auth_epoch FROM users WHERE 1=0").execute(&self.pool).await.is_err(){
            sqlx::query("ALTER TABLE users ADD COLUMN auth_epoch BIGINT NOT NULL DEFAULT 0").execute(&self.pool).await.map_err(failure("账户授权版本字段升级失败"))?;
        }
        Ok(())
    }
    pub async fn create_user(&self,username:&str,password_hash:&str,role:&str)->Result<UserRecord,String>{
        self.create_user_inner(username,password_hash,role,None).await
    }
    pub async fn admin_create_user(&self,actor:i64,username:&str,password_hash:&str)->Result<UserRecord,String>{
        self.create_user_inner(username,password_hash,"user",Some(actor)).await
    }
    async fn create_user_inner(&self,username:&str,password_hash:&str,role:&str,actor:Option<i64>)->Result<UserRecord,String>{
        if username.chars().count()>191{return Err("用户名太长".into())}
        let now=Utc::now().to_rfc3339();let mut tx=self.pool.begin().await.map_err(failure("创建账户事务失败"))?;
        let insert=self.sql("INSERT INTO users(username,password_hash,role,created_at) VALUES (?,?,?,?)");
        sqlx::query(&insert).bind(username).bind(password_hash).bind(role).bind(&now).execute(&mut *tx).await.map_err(failure("用户名已存在或账户创建失败"))?;
        let select=self.sql("SELECT id,username,role,created_at,auth_epoch FROM users WHERE username=?");
        let row=sqlx::query(&select).bind(username).fetch_one(&mut *tx).await.map_err(failure("读取新账户失败"))?;
        let rec=user_row(row).map_err(failure("账户数据格式不兼容"))?;
        if let Some(actor)=actor{self.append_event_tx(&mut tx,actor,"account_created",&rec.id.to_string(),"").await?;}
        tx.commit().await.map_err(failure("保存账户失败"))?;Ok(rec)
    }
    pub async fn find_user_by_username(&self,username:&str)->Result<Option<UserAuthRecord>,String>{
        let q=self.sql("SELECT id,username,password_hash,role,auth_epoch FROM users WHERE username=?");
        let row=sqlx::query(&q).bind(username).fetch_optional(&self.pool).await.map_err(failure("查询账户失败"))?;
        row.map(|r|Ok(UserAuthRecord{id:r.try_get("id")?,username:text_col(&r,"username")?,password_hash:text_col(&r,"password_hash")?,role:text_col(&r,"role")?,auth_epoch:r.try_get("auth_epoch")?})).transpose().map_err(failure("账户数据格式不兼容"))
    }
    pub async fn account_current(&self,id:i64,username:&str,role:&str,epoch:i64)->Result<bool,String>{
        if epoch<0||!matches!(role,"admin"|"user"){return Ok(false)}
        let q=self.sql("SELECT auth_epoch FROM users WHERE id=? AND username=? AND role=?");
        let row=sqlx::query(&q).bind(id).bind(username).bind(role).fetch_optional(&self.pool).await.map_err(failure("账号授权检查失败"))?;
        match row{Some(r)=>Ok(r.try_get::<i64,_>("auth_epoch").map_err(failure("账号授权版本数据无效"))?==epoch),None=>Ok(false)}
    }
    pub async fn admin_account_policy(&self,actor:i64,id:i64,expected:i64,next:i64,password_hash:Option<&str>,action:&'static str)->Result<(),String>{
        let mut tx=self.pool.begin().await.map_err(failure("账户管理事务失败"))?;
        let result=if let Some(hash)=password_hash{
            let q=self.sql("UPDATE users SET auth_epoch=?,password_hash=? WHERE id=? AND role='user' AND auth_epoch=?");
            sqlx::query(&q).bind(next).bind(hash).bind(id).bind(expected).execute(&mut *tx).await
        }else{
            let q=self.sql("UPDATE users SET auth_epoch=? WHERE id=? AND role='user' AND auth_epoch=?");
            sqlx::query(&q).bind(next).bind(id).bind(expected).execute(&mut *tx).await
        }.map_err(failure("账号管理操作失败"))?;
        if result.rows_affected()!=1{return Err("账号状态已经变化或不是普通用户".into())}
        // Password reset/disable/enable must retire every existing device grant in the same transaction.
        let revoke=self.sql("DELETE FROM host_grants WHERE owner_id=?");
        sqlx::query(&revoke).bind(id).execute(&mut *tx).await.map_err(failure("撤销设备授权失败"))?;
        self.append_event_tx(&mut tx,actor,action,&id.to_string(),"").await?;
        tx.commit().await.map_err(failure("账户管理事务提交失败"))?;Ok(())
    }
    pub async fn update_user_password_hash(&self,id:i64,old:&str,new:&str)->Result<(),String>{
        let q=self.sql("UPDATE users SET password_hash=? WHERE id=? AND password_hash=?");
        sqlx::query(&q).bind(new).bind(id).bind(old).execute(&self.pool).await.map_err(failure("更新账户安全哈希失败"))?;Ok(())
    }
    pub async fn list_users(&self)->Result<Vec<UserRecord>,String>{
        sqlx::query("SELECT id,username,role,created_at,auth_epoch FROM users ORDER BY id ASC").fetch_all(&self.pool).await.map_err(failure("读取用户列表失败"))?.into_iter().map(user_row).collect::<Result<_,_>>().map_err(failure("用户数据格式不兼容"))
    }
    pub async fn upsert_device(&self,dev:&DeviceRecord)->Result<(),String>{
        let owner=dev.owner_id.ok_or_else(||"设备必须通过已登录账号登记".to_string())?;
        if dev.device_id.is_empty()||dev.device_id.chars().count()>191{return Err("设备代码无效".into())}
        let mut tx=self.pool.begin().await.map_err(failure("设备登记事务失败"))?;
        let q=self.sql(if self.kind==DbKind::Sqlite{"SELECT owner_id FROM devices WHERE device_id=?"}else{"SELECT owner_id FROM devices WHERE device_id=? FOR UPDATE"});
        let found=sqlx::query(&q).bind(&dev.device_id).fetch_optional(&mut *tx).await.map_err(failure("查询设备登记失败"))?;
        if let Some(row)=found{
            let existing:Option<i64>=row.try_get("owner_id").map_err(failure("设备归属数据格式不兼容"))?;
            if existing!=Some(owner){return Err("设备已归属其他账号或需要重新登记".into())}
            let q=self.sql("UPDATE devices SET name=?,os=?,access_password='',monitors_json=?,last_ip=?,last_seen=? WHERE device_id=? AND owner_id=?");
            sqlx::query(&q).bind(&dev.name).bind(&dev.os).bind(&dev.monitors_json).bind(&dev.last_ip).bind(&dev.last_seen).bind(&dev.device_id).bind(owner).execute(&mut *tx).await.map_err(failure("更新设备登记失败"))?;
        }else{
            let q=self.sql("INSERT INTO devices(device_id,owner_id,name,remark,os,access_password,monitors_json,last_ip,last_seen) VALUES (?,?,?,?,?,'',?,?,?)");
            sqlx::query(&q).bind(&dev.device_id).bind(owner).bind(&dev.name).bind(&dev.remark).bind(&dev.os).bind(&dev.monitors_json).bind(&dev.last_ip).bind(&dev.last_seen).execute(&mut *tx).await.map_err(failure("设备已归属其他账号或登记失败"))?;
        }
        tx.commit().await.map_err(failure("保存设备登记失败"))?;Ok(())
    }
    pub async fn get_device(&self,id:&str)->Result<Option<DeviceRecord>,String>{
        let q=self.sql(&format!("{DEVICE_COLUMNS} WHERE device_id=?"));
        sqlx::query(&q).bind(id).fetch_optional(&self.pool).await.map_err(failure("查询设备失败"))?.map(device_row).transpose().map_err(failure("设备数据格式不兼容"))
    }
    pub async fn list_devices(&self,owner:Option<i64>)->Result<Vec<DeviceRecord>,String>{
        let rows=if let Some(uid)=owner{
            let q=self.sql(&format!("{DEVICE_COLUMNS} WHERE owner_id=? ORDER BY last_seen DESC"));
            sqlx::query(&q).bind(uid).fetch_all(&self.pool).await
        }else{sqlx::query(&format!("{DEVICE_COLUMNS} ORDER BY last_seen DESC")).fetch_all(&self.pool).await}.map_err(failure("读取设备列表失败"))?;
        rows.into_iter().map(device_row).collect::<Result<_,_>>().map_err(failure("设备数据格式不兼容"))
    }
    pub async fn update_device_meta(&self,id:&str,remark:Option<&str>,_password:Option<&str>,_owner:Option<i64>)->Result<(),String>{
        if let Some(r)=remark{
            let q=self.sql("UPDATE devices SET remark=? WHERE device_id=?");
            sqlx::query(&q).bind(r).bind(id).execute(&self.pool).await.map_err(failure("更新备注失败"))?;
        }Ok(())
    }
    pub async fn delete_device(&self,id:&str)->Result<(),String>{
        let mut tx=self.pool.begin().await.map_err(failure("删除设备事务失败"))?;
        let q=self.sql("DELETE FROM devices WHERE device_id=?");
        sqlx::query(&q).bind(id).execute(&mut *tx).await.map_err(failure("删除设备失败"))?;
        let q=self.sql("DELETE FROM host_grants WHERE device_id=?");
        sqlx::query(&q).bind(id).execute(&mut *tx).await.map_err(failure("撤销已删除设备授权失败"))?;
        tx.commit().await.map_err(failure("删除设备事务提交失败"))?;Ok(())
    }
    /// Lock and verify the account and enrolled device inside the grant mutation transaction.
    async fn lock_grant_owner(&self,tx:&mut Transaction<'_,Any>,device_id:&str,owner:i64,epoch:i64)->Result<(),String>{
        if epoch<0{return Err("账号授权无效".into())}
        let q=self.sql(if self.kind==DbKind::Sqlite{"SELECT auth_epoch FROM users WHERE id=? AND role IN ('admin','user')"}else{"SELECT auth_epoch FROM users WHERE id=? AND role IN ('admin','user') FOR UPDATE"});
        let account=sqlx::query(&q).bind(owner).fetch_optional(&mut **tx).await.map_err(failure("账号授权检查失败"))?;
        if account.and_then(|r|r.try_get::<i64,_>("auth_epoch").ok())!=Some(epoch){return Err("账号授权状态已经变化".into())}
        let q=self.sql(if self.kind==DbKind::Sqlite{"SELECT owner_id FROM devices WHERE device_id=?"}else{"SELECT owner_id FROM devices WHERE device_id=? FOR UPDATE"});
        let device=sqlx::query(&q).bind(device_id).fetch_optional(&mut **tx).await.map_err(failure("设备归属检查失败"))?;
        if device.and_then(|r|r.try_get::<Option<i64>,_>("owner_id").ok().flatten())!=Some(owner){return Err("仅设备所属账号可管理本机授权".into())}
        Ok(())
    }
    /// At most one persistent authorization per device. Replacement makes every prior secret invalid.
    pub async fn issue_host_grant(&self,g:&HostGrantRecord)->Result<(),String>{
        let valid_hex=|s:&str,n:usize|s.len()==n&&s.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'));
        let now=Utc::now().timestamp();
        if g.device_id.is_empty()||g.device_id.chars().count()>191||uuid::Uuid::parse_str(&g.grant_id).is_err()||
            !valid_hex(&g.token_hash,64)||!valid_hex(&g.generation,32)||g.expires_at<=now||g.expires_at>now+30*24*60*60{
            return Err("设备授权字段无效".into())
        }
        let mut tx=self.pool.begin().await.map_err(failure("设备授权事务启动失败"))?;
        self.lock_grant_owner(&mut tx,&g.device_id,g.owner_id,g.auth_epoch).await?;
        let q=self.sql("DELETE FROM host_grants WHERE device_id=?");
        sqlx::query(&q).bind(&g.device_id).execute(&mut *tx).await.map_err(failure("旧设备授权撤销失败"))?;
        let q=self.sql("INSERT INTO host_grants(device_id,owner_id,auth_epoch,grant_id,token_hash,generation,expires_at) VALUES (?,?,?,?,?,?,?)");
        sqlx::query(&q).bind(&g.device_id).bind(g.owner_id).bind(g.auth_epoch).bind(&g.grant_id).bind(&g.token_hash).bind(&g.generation).bind(g.expires_at)
            .execute(&mut *tx).await.map_err(failure("设备授权保存失败"))?;
        self.append_event_tx(&mut tx,g.owner_id,"host_grant_issued",&g.device_id,"").await?;
        tx.commit().await.map_err(failure("设备授权事务提交失败"))?;Ok(())
    }
    pub async fn find_current_host_grant(&self,device_id:&str,digest:&str,generation:&str,now:i64)->Result<Option<HostGrantRecord>,String>{
        let q=self.sql("SELECT g.device_id,g.owner_id,g.auth_epoch,g.grant_id,g.token_hash,g.generation,g.expires_at FROM host_grants g INNER JOIN devices d ON d.device_id=g.device_id AND d.owner_id=g.owner_id INNER JOIN users u ON u.id=g.owner_id AND u.auth_epoch=g.auth_epoch WHERE g.device_id=? AND g.token_hash=? AND g.generation=? AND g.expires_at>? AND u.auth_epoch>=0 AND u.role IN ('admin','user')");
        sqlx::query(&q).bind(device_id).bind(digest).bind(generation).bind(now).fetch_optional(&self.pool).await.map_err(failure("设备授权校验失败"))?
            .map(host_grant_row).transpose().map_err(failure("设备授权记录无效"))
    }
    /// Grant connections can update an existing device's presence, never re-enroll/delegate.
    pub async fn update_granted_device(&self,g:&HostGrantRecord,device:&DeviceRecord)->Result<(),String>{
        if device.device_id!=g.device_id||device.owner_id!=Some(g.owner_id){return Err("设备授权范围不匹配".into())}
        let q=self.sql("UPDATE devices SET name=?,os=?,access_password='',monitors_json=?,last_ip=?,last_seen=? WHERE device_id=? AND owner_id=? AND EXISTS (SELECT 1 FROM host_grants g INNER JOIN users u ON u.id=g.owner_id AND u.auth_epoch=g.auth_epoch WHERE g.device_id=? AND g.owner_id=? AND g.auth_epoch=? AND g.grant_id=? AND g.token_hash=? AND g.generation=? AND g.expires_at>? AND u.auth_epoch>=0 AND u.role IN ('admin','user'))");
        let result=sqlx::query(&q).bind(&device.name).bind(&device.os).bind(&device.monitors_json).bind(&device.last_ip).bind(&device.last_seen)
            .bind(&g.device_id).bind(g.owner_id).bind(&g.device_id).bind(g.owner_id).bind(g.auth_epoch).bind(&g.grant_id).bind(&g.token_hash)
            .bind(&g.generation).bind(Utc::now().timestamp()).execute(&self.pool).await.map_err(failure("专用设备状态更新失败"))?;
        if result.rows_affected()!=1{return Err("设备授权已失效或设备不存在".into())}Ok(())
    }
    pub async fn revoke_host_grant(&self,device_id:&str,owner:i64,epoch:i64,expected_id:Option<&str>)->Result<Option<String>,String>{
        let mut tx=self.pool.begin().await.map_err(failure("撤销事务启动失败"))?;
        self.lock_grant_owner(&mut tx,device_id,owner,epoch).await?;
        let q=self.sql("SELECT grant_id FROM host_grants WHERE device_id=? AND owner_id=?");
        let row=sqlx::query(&q).bind(device_id).bind(owner).fetch_optional(&mut *tx).await.map_err(failure("读取待撤销授权失败"))?;
        let id=row.map(|r|text_col(&r,"grant_id")).transpose().map_err(failure("设备授权记录无效"))?;
        if let Some(id)=id.as_deref(){
            if expected_id.is_some_and(|expected|expected!=id){return Err("设备授权已变化，拒绝撤销其他授权".into())}
            let q=self.sql("DELETE FROM host_grants WHERE device_id=? AND owner_id=? AND grant_id=?");
            let result=sqlx::query(&q).bind(device_id).bind(owner).bind(id).execute(&mut *tx).await.map_err(failure("撤销设备授权失败"))?;
            if result.rows_affected()!=1{return Err("设备授权已变化".into())}
            self.append_event_tx(&mut tx,owner,"host_grant_revoked",device_id,"").await?;
        }
        tx.commit().await.map_err(failure("撤销事务提交失败"))?;Ok(id)
    }
    // Only fixed action names and bounded IDs are recorded. No payloads, credentials or remote content.
    async fn append_event_tx(&self,tx:&mut Transaction<'_,Any>,actor:i64,action:&'static str,target:&str,session:&str)->Result<(),String>{
        if !matches!(action,"account_created"|"account_disabled"|"account_enabled"|"account_password_reset"|"config_change_requested"|"database_migration_requested"|"update_requested"|"control_connected"|"control_disconnected"|"host_grant_issued"|"host_grant_revoked")||target.chars().count()>191||session.len()>36{return Err("审计字段无效".into())}
        let q=self.sql("INSERT INTO audit_events(actor_id,action,target,session_id,created_at) VALUES (?,?,?,?,?)");
        sqlx::query(&q).bind(actor).bind(action).bind(target).bind(session).bind(Utc::now().to_rfc3339()).execute(&mut **tx).await.map_err(failure("审计记录保存失败"))?;Ok(())
    }
    pub async fn append_event(&self,actor:i64,action:&'static str,target:&str,session:&str)->Result<(),String>{
        let mut tx=self.pool.begin().await.map_err(failure("审计事务失败"))?;
        self.append_event_tx(&mut tx,actor,action,target,session).await?;
        tx.commit().await.map_err(failure("审计事务提交失败"))?;Ok(())
    }
    pub async fn audit_page(&self,before:Option<i64>,limit:u32)->Result<Vec<AuditRecord>,String>{
        let max=i64::from(limit.clamp(1,100)+1);
        let rows=if let Some(cursor)=before{
            let q=self.sql("SELECT id,actor_id,action,target,session_id,created_at FROM audit_events WHERE id<? ORDER BY id DESC LIMIT ?");
            sqlx::query(&q).bind(cursor).bind(max).fetch_all(&self.pool).await
        }else{
            let q=self.sql("SELECT id,actor_id,action,target,session_id,created_at FROM audit_events ORDER BY id DESC LIMIT ?");
            sqlx::query(&q).bind(max).fetch_all(&self.pool).await
        }.map_err(failure("读取审计记录失败"))?;
        rows.into_iter().map(audit_row).collect::<Result<_,_>>().map_err(failure("审计记录格式错误"))
    }
    async fn snapshot(&self)->Result<Snapshot,String>{
        let mut tx=self.pool.begin().await.map_err(failure("读取数据快照失败"))?;
        let snap=snapshot_tx(&mut tx).await?;
        tx.commit().await.map_err(failure("完成数据快照失败"))?;Ok(snap)
    }
    /// Maintenance-only. Destination may contain schema but no user or device data.
    pub async fn migration_plan(&self,target:&Database)->Result<MigrationReport,String>{
        let src=self.snapshot().await?;let dst=target.snapshot().await?;
        if !dst.users.is_empty()||!dst.devices.is_empty()||!dst.audit.is_empty()||!dst.host_grants.is_empty(){return Err("目标库已存在数据，拒绝覆盖".into())}
        Ok(MigrationReport{source:self.kind.as_str().into(),target:target.kind.as_str().into(),users:src.users.len(),devices:src.devices.len(),audit_events:src.audit.len(),host_grants:src.host_grants.len(),verified:false})
    }
    pub async fn migrate_to(&self,target:&Database)->Result<MigrationReport,String>{
        let src=self.snapshot().await?;
        let mut tx=target.pool.begin().await.map_err(failure("目标事务启动失败"))?;
        let dst=snapshot_tx(&mut tx).await?;
        if !dst.users.is_empty()||!dst.devices.is_empty()||!dst.audit.is_empty()||!dst.host_grants.is_empty(){return Err("目标库已存在数据，拒绝覆盖".into())}
        let uq=target.sql("INSERT INTO users(id,username,password_hash,role,created_at,auth_epoch) VALUES (?,?,?,?,?,?)");
        for (u,hash) in &src.users{sqlx::query(&uq).bind(u.id).bind(&u.username).bind(hash).bind(&u.role).bind(&u.created_at).bind(u.auth_epoch).execute(&mut *tx).await.map_err(failure("目标用户数据迁移失败，事务未提交"))?;}
        let dq=target.sql("INSERT INTO devices(device_id,owner_id,name,remark,os,access_password,monitors_json,last_ip,last_seen) VALUES (?,?,?,?,?,?,?,?,?)");
        for d in &src.devices{sqlx::query(&dq).bind(&d.device_id).bind(d.owner_id).bind(&d.name).bind(&d.remark).bind(&d.os).bind(&d.access_password).bind(&d.monitors_json).bind(&d.last_ip).bind(&d.last_seen).execute(&mut *tx).await.map_err(failure("目标设备数据迁移失败，事务未提交"))?;}
        let aq=target.sql("INSERT INTO audit_events(id,actor_id,action,target,session_id,created_at) VALUES (?,?,?,?,?,?)");
        for a in &src.audit{sqlx::query(&aq).bind(a.id).bind(a.actor_id).bind(&a.action).bind(&a.target).bind(&a.session_id).bind(&a.created_at).execute(&mut *tx).await.map_err(failure("审计记录迁移失败，事务未提交"))?;}
        let gq=target.sql("INSERT INTO host_grants(device_id,owner_id,auth_epoch,grant_id,token_hash,generation,expires_at) VALUES (?,?,?,?,?,?,?)");
        for g in &src.host_grants{sqlx::query(&gq).bind(&g.device_id).bind(g.owner_id).bind(g.auth_epoch).bind(&g.grant_id).bind(&g.token_hash).bind(&g.generation).bind(g.expires_at).execute(&mut *tx).await.map_err(failure("目标设备授权迁移失败，事务未提交"))?;}
        let readback=snapshot_tx(&mut tx).await?;
        if readback!=src{return Err("迁移逐项一致性校验失败，事务未提交".into())}
        if target.kind==DbKind::Postgres&&!src.users.is_empty(){
            sqlx::query("SELECT setval(pg_get_serial_sequence('users','id'), MAX(id), true) FROM users").execute(&mut *tx).await.map_err(failure("目标用户 ID 序列校正失败"))?;
        }
        if target.kind==DbKind::Postgres&&!src.audit.is_empty(){
            sqlx::query("SELECT setval(pg_get_serial_sequence('audit_events','id'), MAX(id), true) FROM audit_events").execute(&mut *tx).await.map_err(failure("审计 ID 序列校正失败"))?;
        }
        tx.commit().await.map_err(failure("目标数据提交失败，未切换数据库"))?;
        if target.snapshot().await?!=src{return Err("目标提交后复核失败，未切换数据库".into())}
        if self.snapshot().await?!=src{return Err("迁移期间源库发生变化，未切换数据库".into())}
        Ok(MigrationReport{source:self.kind.as_str().into(),target:target.kind.as_str().into(),users:src.users.len(),devices:src.devices.len(),audit_events:src.audit.len(),host_grants:src.host_grants.len(),verified:true})
    }
}
const DEVICE_COLUMNS:&str="SELECT device_id,owner_id,name,remark,os,access_password,monitors_json,last_ip,last_seen FROM devices";
// SQLx Any may expose MySQL TEXT/LONGTEXT as bytes. Decode only valid UTF-8;
// never use lossy conversion for password hashes or migrated data.
fn text_col(row:&AnyRow,col:&str)->Result<String,sqlx::Error>{
    match row.try_get::<String,_>(col){
        Ok(value)=>Ok(value),
        Err(original)=>match row.try_get::<Vec<u8>,_>(col){
            Ok(bytes)=>String::from_utf8(bytes).map_err(|e|sqlx::Error::Decode(Box::new(e))),
            Err(_)=>Err(original)
        }
    }
}
fn user_row(r:AnyRow)->Result<UserRecord,sqlx::Error>{Ok(UserRecord{id:r.try_get("id")?,username:text_col(&r,"username")?,role:text_col(&r,"role")?,created_at:text_col(&r,"created_at")?,auth_epoch:r.try_get("auth_epoch")?})}
fn device_row(r:AnyRow)->Result<DeviceRecord,sqlx::Error>{Ok(DeviceRecord{device_id:text_col(&r,"device_id")?,owner_id:r.try_get("owner_id")?,name:text_col(&r,"name")?,remark:text_col(&r,"remark")?,os:text_col(&r,"os")?,access_password:text_col(&r,"access_password")?,monitors_json:text_col(&r,"monitors_json")?,last_ip:text_col(&r,"last_ip")?,last_seen:text_col(&r,"last_seen")?})}
fn host_grant_row(r:AnyRow)->Result<HostGrantRecord,sqlx::Error>{Ok(HostGrantRecord{device_id:text_col(&r,"device_id")?,owner_id:r.try_get("owner_id")?,auth_epoch:r.try_get("auth_epoch")?,grant_id:text_col(&r,"grant_id")?,token_hash:text_col(&r,"token_hash")?,generation:text_col(&r,"generation")?,expires_at:r.try_get("expires_at")?})}
fn audit_row(r:AnyRow)->Result<AuditRecord,sqlx::Error>{Ok(AuditRecord{id:r.try_get("id")?,actor_id:r.try_get("actor_id")?,action:text_col(&r,"action")?,target:text_col(&r,"target")?,session_id:text_col(&r,"session_id")?,created_at:text_col(&r,"created_at")?})}
async fn snapshot_tx(tx:&mut Transaction<'_,Any>)->Result<Snapshot,String>{
    let mut users=Vec::new();
    let rows=sqlx::query("SELECT id,username,password_hash,role,created_at,auth_epoch FROM users ORDER BY id").fetch_all(&mut **tx).await.map_err(failure("用户快照读取失败"))?;
    for row in rows{let hash=text_col(&row,"password_hash").map_err(failure("账户哈希数据格式错误"))?;users.push((user_row(row).map_err(failure("账户快照格式错误"))?,hash))}
    let mut devices=sqlx::query(&format!("{DEVICE_COLUMNS} ORDER BY device_id")).fetch_all(&mut **tx).await.map_err(failure("设备快照读取失败"))?.into_iter().map(device_row).collect::<Result<Vec<_>,_>>().map_err(failure("设备快照格式错误"))?;
    // Compare one deterministic Rust ordering even when database collations differ.
    devices.sort_by(|a,b|a.device_id.cmp(&b.device_id));users.sort_by_key(|(u,_)|u.id);
    let audit=sqlx::query("SELECT id,actor_id,action,target,session_id,created_at FROM audit_events ORDER BY id").fetch_all(&mut **tx).await.map_err(failure("审计快照读取失败"))?.into_iter().map(audit_row).collect::<Result<Vec<_>,_>>().map_err(failure("审计快照格式错误"))?;
    let mut host_grants=sqlx::query("SELECT device_id,owner_id,auth_epoch,grant_id,token_hash,generation,expires_at FROM host_grants ORDER BY device_id").fetch_all(&mut **tx).await.map_err(failure("设备授权快照读取失败"))?.into_iter().map(host_grant_row).collect::<Result<Vec<_>,_>>().map_err(failure("设备授权快照无效"))?;
    host_grants.sort_by(|a,b|a.device_id.cmp(&b.device_id));
    Ok(Snapshot{users,devices,audit,host_grants})
}
#[cfg(test)]
mod tests{
    use super::*;
    async fn populate(db:&Database)->(UserRecord,DeviceRecord){
        let owner=db.create_user("owner","test-hash","admin").await.unwrap();
        let dev=DeviceRecord{device_id:"test-device".into(),owner_id:Some(owner.id),name:"中文设备".into(),remark:"备注".into(),os:"Windows".into(),access_password:"not persisted".into(),monitors_json:"[]".into(),last_ip:"127.0.0.1".into(),last_seen:Utc::now().to_rfc3339()};
        db.upsert_device(&dev).await.unwrap();
        let other=db.admin_create_user(owner.id,"other","hash2").await.unwrap();
        assert!(db.account_current(other.id,"other","user",0).await.unwrap());db.admin_account_policy(owner.id,other.id,0,-1,None,"account_disabled").await.unwrap();assert!(!db.account_current(other.id,"other","user",0).await.unwrap());
        let mut forged=dev.clone();forged.owner_id=Some(other.id);assert!(db.upsert_device(&forged).await.is_err());
        assert_eq!(db.get_device(&dev.device_id).await.unwrap().unwrap().owner_id,Some(owner.id));
        assert_eq!(db.list_devices(Some(owner.id)).await.unwrap().len(),1);
        let page=db.audit_page(None,1).await.unwrap();assert_eq!(page.len(),2);assert_eq!(page[0].action,"account_disabled");
        assert_eq!(db.audit_page(Some(page[0].id),1).await.unwrap()[0].action,"account_created");
        (owner,dev)
    }
    fn fixture_grant(device_id:&str,owner:i64,epoch:i64)->HostGrantRecord{
        HostGrantRecord{device_id:device_id.into(),owner_id:owner,auth_epoch:epoch,grant_id:uuid::Uuid::new_v4().to_string(),token_hash:"a".repeat(64),generation:"b".repeat(32),expires_at:Utc::now().timestamp()+3600}
    }
    #[tokio::test]async fn host_scope_replacement_revocation_and_account_epoch(){
        let db=Database::open(":memory:").await.unwrap();let (_owner,base)=populate(&db).await;
        let user=db.create_user("grant-owner","hash","user").await.unwrap();
        let mut device=base.clone();device.device_id="grant-device".into();device.owner_id=Some(user.id);db.upsert_device(&device).await.unwrap();
        let mut g=fixture_grant(&device.device_id,user.id,0);
        let mut forged=g.clone();forged.owner_id=1;assert!(db.issue_host_grant(&forged).await.is_err());
        db.issue_host_grant(&g).await.unwrap();
        let find=|id:&str,digest:&str,generation:&str| (id.to_owned(),digest.to_owned(),generation.to_owned());
        let now=Utc::now().timestamp();
        for (id,digest,generation) in [find("wrong",&g.token_hash,&g.generation),find(&device.device_id,&"f".repeat(64),&g.generation),find(&device.device_id,&g.token_hash,&"c".repeat(32))]{
            assert!(db.find_current_host_grant(&id,&digest,&generation,now).await.unwrap().is_none());
        }
        assert!(db.find_current_host_grant(&g.device_id,&g.token_hash,&g.generation,g.expires_at).await.unwrap().is_none());
        assert_eq!(db.find_current_host_grant(&g.device_id,&g.token_hash,&g.generation,now).await.unwrap().unwrap().grant_id,g.grant_id);
        let old=g.clone();g.grant_id=uuid::Uuid::new_v4().to_string();g.token_hash="c".repeat(64);db.issue_host_grant(&g).await.unwrap();
        assert!(db.find_current_host_grant(&old.device_id,&old.token_hash,&old.generation,now).await.unwrap().is_none());
        assert!(db.revoke_host_grant(&g.device_id,user.id,0,Some(&old.grant_id)).await.is_err());
        assert!(db.revoke_host_grant(&g.device_id,1,0,None).await.is_err());
        assert_eq!(db.revoke_host_grant(&g.device_id,user.id,0,Some(&g.grant_id)).await.unwrap(),Some(g.grant_id.clone()));
        assert!(db.find_current_host_grant(&g.device_id,&g.token_hash,&g.generation,now).await.unwrap().is_none());
        db.issue_host_grant(&g).await.unwrap();
        db.admin_account_policy(1,user.id,0,-1,None,"account_disabled").await.unwrap();
        assert!(db.find_current_host_grant(&g.device_id,&g.token_hash,&g.generation,now).await.unwrap().is_none());
        db.admin_account_policy(1,user.id,-1,2,None,"account_enabled").await.unwrap();
        assert!(db.find_current_host_grant(&g.device_id,&g.token_hash,&g.generation,now).await.unwrap().is_none());
        assert!(db.issue_host_grant(&g).await.is_err());
        g.auth_epoch=2;db.issue_host_grant(&g).await.unwrap();
        db.delete_device(&g.device_id).await.unwrap();db.upsert_device(&device).await.unwrap();
        assert!(db.find_current_host_grant(&g.device_id,&g.token_hash,&g.generation,now).await.unwrap().is_none());
    }
    #[tokio::test]async fn sqlite_lifecycle_and_migration(){
        let src=Database::open(":memory:").await.unwrap();let (owner,dev)=populate(&src).await;
        let grant=fixture_grant(&dev.device_id,owner.id,owner.auth_epoch);src.issue_host_grant(&grant).await.unwrap();
        sqlx::query("INSERT INTO devices(device_id,owner_id,name,remark,os,access_password,monitors_json,last_ip,last_seen) VALUES ('legacy',NULL,'legacy','','Windows','unused','[]','','2026-01-01')").execute(&src.pool).await.unwrap();
        let target=Database::open(":memory:").await.unwrap();let plan=src.migration_plan(&target).await.unwrap();assert_eq!((plan.users,plan.devices),(2,2));
        let report=src.migrate_to(&target).await.unwrap();assert!(report.verified);assert_eq!(report.host_grants,1);
        assert!(target.find_current_host_grant(&grant.device_id,&grant.token_hash,&grant.generation,Utc::now().timestamp()).await.unwrap().is_some());
        assert_eq!(target.find_user_by_username("owner").await.unwrap().unwrap().password_hash,"test-hash");
        assert_eq!(target.find_user_by_username("other").await.unwrap().unwrap().auth_epoch,-1);
        assert_eq!(target.get_device(&dev.device_id).await.unwrap().unwrap().owner_id,Some(owner.id));
        assert_eq!(target.get_device("legacy").await.unwrap().unwrap().owner_id,None);
        assert!(src.migrate_to(&target).await.is_err());assert_eq!(src.list_users().await.unwrap().len(),2);
        let next=target.create_user("next","hash","user").await.unwrap();assert!(next.id>2);
    }
    #[tokio::test]async fn external_migration_when_test_database_provided(){
        let require=std::env::var("UULINK_REQUIRE_EXTERNAL_DB_TESTS").as_deref()==Ok("1");
        for (kind,var) in [(DbKind::Postgres,"UULINK_TEST_POSTGRES_DSN"),(DbKind::MySql,"UULINK_TEST_MYSQL_DSN")]{
            let Ok(dsn)=std::env::var(var)else{assert!(!require,"external test DSN missing: {var}");continue};
            let target=Database::connect(kind,&dsn).await.unwrap();
            let source=Database::open(":memory:").await.unwrap();let (owner,dev)=populate(&source).await;
            let grant=fixture_grant(&dev.device_id,owner.id,owner.auth_epoch);source.issue_host_grant(&grant).await.unwrap();
            sqlx::query("INSERT INTO devices(device_id,owner_id,name,remark,os,access_password,monitors_json,last_ip,last_seen) VALUES ('legacy',NULL,'legacy','','Windows','unused','[]','','2026-01-01')").execute(&source.pool).await.unwrap();
            assert!(source.migration_plan(&target).await.is_ok(),"dedicated empty test DB required");
            assert!(source.migrate_to(&target).await.unwrap_or_else(|e|panic!("{} migration failed: {e}",kind.as_str())).verified);
            assert_eq!(target.find_user_by_username("owner").await.unwrap().unwrap().password_hash,"test-hash");
            assert_eq!(target.get_device("test-device").await.unwrap().unwrap().name,"中文设备");
            let returned=Database::open(":memory:").await.unwrap();assert!(target.migrate_to(&returned).await.unwrap().verified);
            let audit=target.audit_page(None,100).await.unwrap();assert_eq!(audit,returned.audit_page(None,100).await.unwrap());
            assert_eq!(audit.len(),3);
            for db in [&target,&returned]{assert!(db.find_current_host_grant(&grant.device_id,&grant.token_hash,&grant.generation,Utc::now().timestamp()).await.unwrap().is_some());}
            assert!(target.admin_create_user(1,"new","test").await.unwrap().id>2);
            assert!(target.audit_page(None,100).await.unwrap()[0].id>audit[0].id);
        }
    }
}
