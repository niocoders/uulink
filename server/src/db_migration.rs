//! Local maintenance-only migration. Source data remains intact; destination must be empty.
//! The running service holds a shared advisory lock. Migration takes an exclusive lock.
use crate::{config::{ServerConfig,save_config,generate_random_hex},db::{Database,DbKind,MigrationReport,profile_name_valid}};
use fs2::FileExt;
use std::{fs::{self,File,OpenOptions},path::{Path,PathBuf}};

pub fn lock_service(path:&Path,exclusive:bool)->Result<File,String>{
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or_else(||Path::new("."));
    fs::create_dir_all(parent).map_err(|_|"无法创建服务数据目录".to_string())?;
    let lock_path=parent.join("database-maintenance.lock");
    let mut options=OpenOptions::new();options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]{use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
    let file=options.open(lock_path).map_err(|_|"无法打开数据库维护锁".to_string())?;
    if exclusive {FileExt::try_lock_exclusive(&file)}else{FileExt::try_lock_shared(&file)}.map_err(|_|"服务正在运行或数据库正在维护；请在维护窗口停止服务后再迁移".to_string())?;
    Ok(file)
}
pub async fn open_configured(cfg:&ServerConfig)->Result<Database,String>{
    // Older versions wrote a fake external db_mode while actually using SQLite.
    // Never silently connect to external storage without a verified migration profile.
    if cfg.db_mode=="sqlite"||cfg.db_profile.is_empty(){
        if cfg.db_mode!="sqlite"{tracing::warn!("旧版本外部数据库字段并非实际存储；仍使用原 SQLite，需显式迁移")}
        return Database::open(&cfg.sqlite_path).await;
    }
    let db=Database::profile(&cfg.db_profile).await?;
    if db.kind().as_str()!=cfg.db_mode{return Err("数据库配置类型与已选引擎不一致".into())}
    Ok(db)
}
fn backup_dir(path:&Path)->Result<PathBuf,String>{
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or_else(||Path::new("."));
    let dir=parent.join("db-migration-backups").join(format!("{}-{}",chrono::Utc::now().format("%Y%m%dT%H%M%SZ"),generate_random_hex(4)));
    #[cfg(unix)]{use std::os::unix::fs::DirBuilderExt;let mut builder=fs::DirBuilder::new();builder.recursive(true).mode(0o700).create(&dir).map_err(|_|"建立私有迁移备份目录失败".to_string())?;}
    #[cfg(not(unix))]{fs::create_dir_all(&dir).map_err(|_|"建立迁移备份目录失败".to_string())?;}
    Ok(dir)
}
pub async fn destination(path:&Path,kind:&str,profile:&str)->Result<(Database,Option<PathBuf>),String>{
    if !profile_name_valid(profile){return Err("目标配置名称无效".into())}
    if kind=="sqlite"{
        let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or_else(||Path::new("."));
        let folder=parent.join("migration-targets");
        if fs::symlink_metadata(&folder).is_ok_and(|m|m.file_type().is_symlink()){return Err("目标目录不得是符号链接".into())}
        let target=folder.join(format!("{profile}.db"));
        if fs::symlink_metadata(&target).is_ok_and(|m|m.file_type().is_symlink()){return Err("目标路径不得是符号链接".into())}
        let db=Database::open(target.to_str().ok_or_else(||"目标 SQLite 路径不合法".to_string())?).await?;
        return Ok((db,Some(target)));
    }
    if !matches!(kind,"postgres"|"mysql"){return Err("不支持的数据库类型".into())}
    let db=Database::profile(profile).await?;
    if db.kind().as_str()!=kind{return Err("目标配置类型与选择引擎不一致".into())}
    Ok((db,None))
}
pub async fn execute(path:&Path,mut cfg:ServerConfig,args:&[String])->Result<MigrationReport,String>{
    if !cfg.initialized{return Err("服务端尚未初始化".into())}
    let op=args.first().map(String::as_str).unwrap_or("");
    if !matches!(op,"db-plan"|"db-migrate"){return Err("未知数据库维护命令".into())}
    let kind=args.get(1).ok_or_else(||"请指定 sqlite、postgres 或 mysql".to_string())?;
    let profile=args.get(2).ok_or_else(||"请指定本机目标配置名称".to_string())?;
    if op=="db-migrate"&&!args.iter().any(|s|s=="--confirm-maintenance"){return Err("必须明确确认维护窗口和无活跃会话".into())}
    if op=="db-migrate"&&args.iter().any(|s|s=="--backup-confirmed")==false&&cfg.db_mode!="sqlite"&&!cfg.db_profile.is_empty(){
        return Err("外部源数据库需要独立一致性备份；确认完成后使用 --backup-confirmed".into())
    }
    let _lock=lock_service(path,true)?;
    let source=open_configured(&cfg).await?;
    let (target,local_path)=destination(path,kind,profile).await?;
    let report=source.migration_plan(&target).await?;
    if op=="db-plan"{return Ok(report)}
    let backup=backup_dir(path)?;
    save_config(&backup.join("config.before.toml"),&cfg)?;
    if source.kind()==DbKind::Sqlite{source.verified_sqlite_backup(&backup.join("source.db")).await?;}
    let result=source.migrate_to(&target).await?;
    // The old database stays intact. Only a verified complete target updates the config.
    cfg.external_db_dsn.clear();
    cfg.db_mode=kind.to_string();
    if let Some(local)=local_path{
        cfg.sqlite_path=local.to_str().ok_or_else(||"目标 SQLite 路径不合法".to_string())?.to_owned();
        cfg.db_profile.clear();
    }else{cfg.db_profile=profile.to_string();}
    if !result.verified{return Err("数据未通过一致性校验，未切换".into())}
    save_config(path,&cfg)?;
    Ok(result)
}
