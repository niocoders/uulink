#!/usr/bin/env python3
"""Privileged, fixed-origin UULink updater. Installed locally by a trusted operator.
Only accepts check or a numeric version; does not run release-provided scripts.
"""
import argparse
import fcntl
import hashlib
import json
import os
import pathlib
import pwd
import re
import shutil
import stat
import subprocess
import tempfile
import tarfile
import time

ROOT = pathlib.Path("/var/lib/uulink-updater")
INSTALL = pathlib.Path("/opt/uulink")
KEY = pathlib.Path("/etc/uulink/update-public.pem")
BACKUPS = pathlib.Path("/var/backups/uulink")
BINARY = INSTALL / "uulink-server"
DATA = INSTALL / "data"
ASSET = "uulink-server-linux-x86_64"
API = "https://api.github.com/repos/niocoders/uulink/releases"
DOWNLOAD = "https://github.com/niocoders/uulink/releases/download"
PORT = os.environ.get("UULINK_HEALTH_PORT", "9527")
if not PORT.isdigit() or not 1 <= int(PORT) <= 65535:
    raise SystemExit("Invalid local health port")
HEALTH = "http://127.0.0.1:" + PORT

def version(text):
    if not isinstance(text, str) or not re.fullmatch(r"(0|[1-9][0-9]{0,5})\.(0|[1-9][0-9]{0,5})\.(0|[1-9][0-9]{0,5})", text):
        raise ValueError("invalid stable version")
    return tuple(map(int,text.split(".")))

def run(args, timeout=30):
    subprocess.run(args, check=True, timeout=timeout, stdin=subprocess.DEVNULL,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

def fetch(url, dest, max_bytes=200*1024*1024):
    run(["curl","--fail","--silent","--show-error","--location","--proto","=https","--proto-redir","=https",
         "--connect-timeout","12","--max-time","180","--max-filesize",str(max_bytes),
         "--user-agent","UULink-Signed-Updater/1","--output",str(dest),url], 190)
    if not dest.is_file() or dest.stat().st_size > max_bytes:
        raise RuntimeError("download size invalid")

def write_status(filename,state,message,**fields):
    data={"state":state,"message":message,"updated_at":int(time.time()),**fields}
    fd,path=tempfile.mkstemp(prefix=".status-",dir=str(ROOT))
    try:
        with os.fdopen(fd,"w",encoding="utf-8") as f:
            json.dump(data,f,ensure_ascii=False);f.flush();os.fsync(f.fileno())
        os.chmod(path,0o644)
        os.replace(path,ROOT/filename)
    finally:
        if os.path.exists(path):os.unlink(path)

def status(state,message,**fields):return write_status("status.json",state,message,**fields)
def db_status(state,message,**fields):return write_status("db-status.json",state,message,**fields)

def health(path="/api/health"):
    raw=subprocess.check_output(["curl","--fail","--silent","--max-time","3",HEALTH+path],
                                stderr=subprocess.DEVNULL,timeout=5)
    data=json.loads(raw)
    if not isinstance(data,dict):raise RuntimeError("invalid health response")
    return data

def trusted_key():
    try:
        s=KEY.lstat()
        return stat.S_ISREG(s.st_mode) and s.st_uid==0 and not(s.st_mode & 0o022)
    except OSError:return False

def verify_manifest(manifest,sig,target):
    if not trusted_key():raise RuntimeError("trusted local public key not configured")
    run(["openssl","dgst","-sha256","-verify",str(KEY),"-signature",str(sig),str(manifest)])
    doc=json.loads(manifest.read_text(encoding="utf-8"))
    if doc.get("version")!=target or doc.get("tag")!="v"+target:raise RuntimeError("signed manifest version mismatch")
    asset=doc.get("server_linux_x64")
    if not isinstance(asset,dict) or asset.get("filename")!=ASSET:
        raise RuntimeError("signed manifest asset mismatch")
    size=asset.get("size");digest=asset.get("sha256")
    if type(size) is not int or not 4<=size<=200*1024*1024 or not isinstance(digest,str) or not re.fullmatch(r"[0-9a-f]{64}",digest):
        raise RuntimeError("signed manifest size or digest invalid")
    if asset.get("url")!=DOWNLOAD+"/v"+target+"/"+ASSET:
        raise RuntimeError("signed manifest URL mismatch")
    return asset

def verify_package(binary,manifest,sig,target):
    asset=verify_manifest(manifest,sig,target)
    if asset["size"]!=binary.stat().st_size:raise RuntimeError("signed manifest asset size mismatch")
    h=hashlib.sha256()
    with binary.open("rb") as f:
        if f.read(4)!=b"\x7fELF":raise RuntimeError("not a Linux ELF binary")
        f.seek(0)
        for chunk in iter(lambda:f.read(1024*1024),b""):h.update(chunk)
    if h.hexdigest()!=asset["sha256"]:raise RuntimeError("signed manifest digest mismatch")

def release(tag=None):
    with tempfile.TemporaryDirectory(prefix=".release-",dir=str(ROOT)) as tmp:
        p=pathlib.Path(tmp)/"release.json"
        fetch(API+("/latest" if tag is None else "/tags/v"+tag),p,1024*1024)
        item=json.loads(p.read_text(encoding="utf-8"))
    latest=str(item.get("tag_name",""))
    if not latest.startswith("v"):raise RuntimeError("invalid release tag")
    latest=latest[1:];version(latest)
    if tag is not None and latest!=tag:raise RuntimeError("release version mismatch")
    if item.get("draft") or item.get("prerelease"):raise RuntimeError("not a stable release")
    names={a.get("name") for a in item.get("assets",[]) if isinstance(a,dict)}
    return dict(latest=latest,signed=ASSET in names and "latest.json" in names and "latest.json.sig" in names and trusted_key(),
                release_url="https://github.com/niocoders/uulink/releases/tag/v"+latest,
                notes=str(item.get("body",""))[:2000])

def check():
    current=health()["version"];version(current)
    status("checking","正在查询官方正式版本",current=current)
    result=release()
    available=version(result["latest"])>version(current)
    # Asset presence is not a verified signature: validate the pinned manifest during check.
    verified=False
    if result["signed"] and available:
        try:
            target=result["latest"]
            with tempfile.TemporaryDirectory(prefix=".check-signature-",dir=str(ROOT)) as tmp:
                manifest=pathlib.Path(tmp)/"latest.json";sig=pathlib.Path(tmp)/"latest.json.sig"
                fetch(DOWNLOAD+"/v"+target+"/latest.json",manifest,1024*1024)
                fetch(DOWNLOAD+"/v"+target+"/latest.json.sig",sig,2048)
                verify_manifest(manifest,sig,target)
                verified=True
        except Exception:verified=False
    result["signed"]=verified
    status("available" if available else "up_to_date",
           ("存在签名已验证的新版本" if verified else "存在新版本；尚未通过本机可信公钥签名验证，不允许自动执行") if available else "当前没有更新的正式版本",
           current=current,**result)

def consume(kind):
    limit=256 if kind=='db-migrate' else 64
    src=ROOT/"requests"/kind
    with tempfile.TemporaryDirectory(prefix=".request-",dir=str(ROOT)) as tmp:
        q=pathlib.Path(tmp)/"request"
        try:os.rename(src,q)
        except FileNotFoundError:return None
        with os.fdopen(os.open(q,os.O_RDONLY|os.O_NOFOLLOW),"rb") as f:
            st=os.fstat(f.fileno())
            if not stat.S_ISREG(st.st_mode) or st.st_size>limit:raise ValueError("invalid request")
            raw=f.read(limit+1)
        return raw.decode("ascii").strip()

def assert_default_install():
    for p in (INSTALL,BINARY,DATA,DATA/"config.toml"):
        if p.is_symlink() or not p.exists():raise RuntimeError("unsupported installation layout")
    # Existing standalone installer stores config and SQLite data under this one directory.
    # Custom/external storage requires a separate migration/backup plan, never guess.
    config=(DATA/"config.toml").read_text(encoding="utf-8")
    if not re.search(r'^\s*db_mode\s*=\s*["\']sqlite["\']\s*$',config,re.M):
        raise RuntimeError("non-SQLite configuration requires manual migration plan")
    match=re.search(r'^\s*sqlite_path\s*=\s*["\']([^"\']+)["\']\s*$',config,re.M)
    if not match:raise RuntimeError("SQLite path missing")
    p=pathlib.Path(match.group(1))
    p=(p if p.is_absolute() else INSTALL/p).resolve()
    if os.path.commonpath([str(DATA.resolve()),str(p)])!=str(DATA.resolve()) or not p.is_file():
        raise RuntimeError("SQLite path must be inside data directory")
    for parent,dirs,files in os.walk(DATA,followlinks=False):
        for name in dirs+files:
            entry=pathlib.Path(parent,name)
            mode=entry.lstat().st_mode
            if not(stat.S_ISREG(mode) or stat.S_ISDIR(mode)):raise RuntimeError("non-regular data requires manual backup plan")

def wait_healthy(expected,initialized):
    for _ in range(30):
        try:
            run(["systemctl","is-active","--quiet","uulink"],timeout=5)
            setup=health("/api/setup/status")
            if health().get("version")==expected and setup.get("initialized")==initialized and setup.get("db_mode")=="sqlite":
                return True
        except Exception:pass
        time.sleep(1)
    return False

def hash_stream(stream):
    h=hashlib.sha256()
    for part in iter(lambda:stream.read(1024*1024),b""):h.update(part)
    return h.hexdigest()

def verify_archive(archive):
    """Read the complete backup, reject unsafe entries and compare actual bytes."""
    expected={}
    for parent,dirs,files in os.walk(DATA,followlinks=False):
        for name in dirs+files:
            path=pathlib.Path(parent,name)
            st=path.lstat()
            if stat.S_ISDIR(st.st_mode):continue
            if not stat.S_ISREG(st.st_mode):raise RuntimeError("backup data has unsafe entry")
            with path.open("rb") as stream:
                expected[path.relative_to(INSTALL).as_posix()]=(st.st_size,hash_stream(stream))
    seen=set()
    with tarfile.open(archive,"r|gz") as tar:
        for item in tar:
            path=pathlib.PurePosixPath(item.name)
            if path.is_absolute() or ".." in path.parts or not path.parts or path.parts[0]!="data":raise RuntimeError("unsafe backup path")
            normalized=path.as_posix()
            if normalized in seen:raise RuntimeError("duplicate backup entry")
            seen.add(normalized)
            if item.isdir():continue
            if not item.isreg() or normalized not in expected:raise RuntimeError("unsafe or unexpected backup file")
            stream=tar.extractfile(item)
            if stream is None:raise RuntimeError("backup file missing")
            with stream:
                if expected.pop(normalized)!=(item.size,hash_stream(stream)):raise RuntimeError("backup data differs from stopped service")
    if expected:raise RuntimeError("backup is missing files")

def replace_binary(source):
    # Fixed path in root-owned install directory; the web account cannot modify it.
    fd,name=tempfile.mkstemp(prefix=".uulink-",dir=str(INSTALL))
    try:
        with os.fdopen(fd,"wb") as f,source.open("rb") as s:
            shutil.copyfileobj(s,f);f.flush();os.fsync(f.fileno())
        os.chmod(name,0o755);os.replace(name,BINARY)
    finally:
        if os.path.exists(name):os.unlink(name)

def trusted_install():
    return INSTALL.stat().st_uid==0 and not(INSTALL.stat().st_mode&0o022) and BINARY.stat().st_uid==0

def apply_binary(binary,target):
    assert_default_install()
    if not trusted_install():
        raise RuntimeError("install directory/binary must be root-owned")
    current=health()["version"];version(current);version(target)
    if version(target)<=version(current):raise RuntimeError("upgrade must be newer")
    initialized=health("/api/setup/status").get("initialized")
    if initialized is not True:raise RuntimeError("server is not initialized")
    stamp=time.strftime("%Y%m%dT%H%M%SZ",time.gmtime())
    backup=BACKUPS/(stamp+"-v"+current)
    backup.mkdir(mode=0o700,parents=True,exist_ok=False)
    replaced=False
    try:
        run(["systemctl","stop","uulink"],60)
        # Validate layout again while the service is stopped, then compare the full archive.
        assert_default_install()
        shutil.copy2(BINARY,backup/"uulink-server")
        run(["tar","--numeric-owner","-C",str(INSTALL),"-czf",str(backup/"data.tar.gz"),"data"],120)
        verify_archive(backup/"data.tar.gz")
        os.sync()
        replace_binary(binary);replaced=True
        try:run(["restorecon",str(BINARY)],10)
        except Exception:pass
        run(["systemctl","start","uulink"],60)
        if not wait_healthy(target,initialized):raise RuntimeError("new version health check failed")
        status("succeeded","升级成功并通过健康检查，保留升级前备份",current=target,previous=current)
    except Exception:
        if replaced:
            try:
                run(["systemctl","stop","uulink"],60)
                replace_binary(backup/"uulink-server")
                # Preserve the failed attempt instead of deleting data.
                os.rename(DATA,INSTALL/("data.failed."+stamp))
                run(["tar","--same-owner","-C",str(INSTALL),"-xzf",str(backup/"data.tar.gz")],120)
                run(["systemctl","start","uulink"],60)
                if not wait_healthy(current,initialized):raise RuntimeError("rollback health check failed")
                status("rolled_back","升级失败，旧版本和原始 SQLite 数据已恢复",current=current,latest=target)
            except Exception:
                status("rollback_failed","升级恢复未通过健康检查，请服务器管理员检查保留的备份")
                raise
        else:
            try:
                run(["systemctl","start","uulink"],60)
                if not wait_healthy(current,initialized):raise RuntimeError("old health failed")
            except Exception:
                status("rollback_failed","升级前准备失败，旧版本恢复健康检查未通过，请检查服务")
                raise
            status("failed","升级前备份或准备失败，未替换原二进制",current=current,latest=target)

def apply(target):
    version(target)
    status("applying","正在校验官方升级包",latest=target)
    result=release(target)
    if not result["signed"]:raise RuntimeError("missing release signature or trusted public key")
    with tempfile.TemporaryDirectory(prefix=".stage-",dir=str(ROOT)) as tmp:
        binary=pathlib.Path(tmp)/ASSET;manifest=pathlib.Path(tmp)/"latest.json";sig=pathlib.Path(tmp)/"latest.json.sig"
        fetch(DOWNLOAD+"/v"+target+"/latest.json",manifest,1024*1024)
        fetch(DOWNLOAD+"/v"+target+"/latest.json.sig",sig,1024*1024)
        fetch(DOWNLOAD+"/v"+target+"/"+ASSET,binary)
        verify_package(binary,manifest,sig,target)
        apply_binary(binary,target)

def migrate_database(raw):
    # Only a fixed engine and locally provisioned profile name, never a URL or command.
    payload=json.loads(raw)
    engine=payload.get("engine");profile=payload.get("profile")
    if engine not in ("sqlite","postgres","mysql") or not isinstance(profile,str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,48}",profile):
        raise ValueError("invalid database profile")
    if not trusted_install() or BINARY.is_symlink():
        raise RuntimeError("unsafe service executable")
    config=DATA/"config.toml"
    if config.is_symlink() or not config.is_file():raise RuntimeError("unsafe config")
    old=health("/api/setup/status")
    if old.get("initialized") is not True:raise RuntimeError("server not initialized")
    previous=old.get("db_mode")
    if previous!="sqlite" and payload.get("backup_confirmed") is not True:raise RuntimeError("external source backup not confirmed")
    user=subprocess.check_output(["systemctl","show","uulink","-p","User","--value"],timeout=8).decode().strip()
    if not re.fullmatch(r"[a-z_][a-z0-9_-]*",user) or pwd.getpwnam(user).pw_uid==0:
        raise RuntimeError("dedicated non-root service account required")
    old_meta=config.stat()
    stamp=time.strftime("%Y%m%dT%H%M%SZ",time.gmtime())
    backup=BACKUPS/(stamp+"-db-migration")
    backup.mkdir(mode=0o700,parents=True,exist_ok=False)
    shutil.copy2(config,backup/"config.toml");os.chmod(backup/"config.toml",0o600)
    db_status("migrating","正在停止服务并执行真实目标库迁移；旧源库将保留",source=previous,target=engine)
    stopped=False
    try:
        run(["systemctl","stop","uulink"],60);stopped=True
        args=["runuser","-u",user,"--",str(BINARY),"db-migrate",engine,profile,"--confirm-maintenance"]
        if payload.get("backup_confirmed") is True:args.append("--backup-confirmed")
        # The app itself obtains an exclusive database lock, verifies backup and copies in a transaction.
        env={**os.environ,"UULINK_CONFIG":str(config)}
        result=subprocess.check_output(args,cwd=str(INSTALL),env=env,stderr=subprocess.DEVNULL,timeout=600)
        report=json.loads(result.decode().strip().splitlines()[-1])
        if not report.get("verified") or report.get("target")!=engine:raise RuntimeError("migration verification failed")
        run(["systemctl","start","uulink"],60)
        for _ in range(30):
            try:
                actual=health("/api/setup/status")
                if actual.get("initialized") is True and actual.get("db_mode")==engine:
                    db_status("succeeded","迁移及新引擎健康检查成功，旧源库保留",source=previous,target=engine,users=report.get("users"),devices=report.get("devices"));return
            except Exception:pass
            time.sleep(1)
        raise RuntimeError("target database health check failed")
    except Exception:
        if not stopped:
            db_status("failed","无法停止服务，未切换数据源");return
        try:
            run(["systemctl","stop","uulink"],60)
            fd,tmp=tempfile.mkstemp(prefix=".db-rollback-",dir=str(DATA));os.close(fd)
            shutil.copyfile(backup/"config.toml",tmp);os.chown(tmp,old_meta.st_uid,old_meta.st_gid);os.chmod(tmp,0o600);os.replace(tmp,config)
            run(["systemctl","start","uulink"],60)
            for _ in range(30):
                try:
                    if health("/api/setup/status").get("db_mode")==previous:
                        db_status("rolled_back","切换未完成，源数据库配置已恢复；目标数据保留供检查");return
                except Exception:pass
                time.sleep(1)
            raise RuntimeError("source restart failed")
        except Exception:
            db_status("rollback_failed","恢复旧数据库配置后健康检查未通过，请服务器管理员检查备份与服务")
            raise

def main():
    parser=argparse.ArgumentParser(description="UULink signed standalone updater")
    parser.add_argument("--manual-version",help="Local operator bootstrap of a signed official release")
    parser.add_argument("--confirm-maintenance",action="store_true",help="Confirm backup and no active sessions")
    args=parser.parse_args()
    if args.manual_version is not None:
        version(args.manual_version)
        if not args.confirm_maintenance:raise SystemExit("Manual update requires explicit maintenance confirmation")
    if os.geteuid()!=0:raise SystemExit("Run only in dedicated root update service")
    if ROOT.is_symlink() or ROOT.stat().st_uid!=0 or ROOT.stat().st_mode&0o022:raise SystemExit("unsafe update root")
    with (ROOT/"worker.lock").open("a") as lock:
        fcntl.flock(lock.fileno(),fcntl.LOCK_EX)
        try:
            # Publish maintenance before moving the apply request out of the spool.
            if args.manual_version is not None:
                apply(args.manual_version)
            elif (ROOT/"requests/db-migrate").exists():
                db_status("migrating","迁移执行器正在准备")
                try:
                    request=consume("db-migrate")
                    if request is not None:migrate_database(request)
                except Exception:
                    try: previous_state=json.loads((ROOT/"db-status.json").read_text()).get("state")
                    except Exception: previous_state=None
                    if previous_state not in ("rolled_back","rollback_failed","succeeded"):db_status("failed","数据库迁移请求失败，未确认切换完成")
                    # Database maintenance failure is distinct from binary update.
                    return
            elif (ROOT/"requests/apply").exists():
                status("applying","升级执行器正在准备任务")
                target=consume("apply")
                if target is not None:apply(target)
            elif (ROOT/"requests/check").exists():
                if consume("check")!="check":raise RuntimeError("invalid check request")
                check()
        except Exception:
            # Do not leak environment, credentials, downloads, or shell output to the web UI.
            try: previous=json.loads((ROOT/"status.json").read_text(encoding="utf-8")).get("state")
            except Exception: previous=None
            if previous not in ("rolled_back","rollback_failed","succeeded"):
                if health_if_safe() is not None:status("failed","升级校验或检查失败；未验证的包不会执行")
                else:status("rollback_failed","无法确认服务健康，请管理员本地检查备份与服务状态")
            raise
def health_if_safe():
    try:return health()
    except Exception:return None
if __name__=="__main__":main()
