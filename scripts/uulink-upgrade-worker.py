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
import re
import shutil
import stat
import subprocess
import tempfile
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

def status(state, message, **fields):
    data={"state":state,"message":message,"updated_at":int(time.time()),**fields}
    fd,path=tempfile.mkstemp(prefix=".status-",dir=str(ROOT))
    try:
        with os.fdopen(fd,"w",encoding="utf-8") as f:
            json.dump(data,f,ensure_ascii=False);f.flush();os.fsync(f.fileno())
        os.chmod(path,0o644)
        os.replace(path,ROOT/"status.json")
    finally:
        if os.path.exists(path):os.unlink(path)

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

def verify_package(binary,manifest,sig,target):
    if not trusted_key():raise RuntimeError("trusted local public key not configured")
    run(["openssl","dgst","-sha256","-verify",str(KEY),"-signature",str(sig),str(manifest)])
    doc=json.loads(manifest.read_text(encoding="utf-8"))
    if doc.get("version")!=target or doc.get("tag")!="v"+target:raise RuntimeError("signed manifest version mismatch")
    asset=doc.get("server_linux_x64")
    if not isinstance(asset,dict) or asset.get("filename")!=ASSET or asset.get("size")!=binary.stat().st_size:
        raise RuntimeError("signed manifest asset mismatch")
    h=hashlib.sha256()
    with binary.open("rb") as f:
        if f.read(4)!=b"\x7fELF":raise RuntimeError("not a Linux ELF binary")
        f.seek(0)
        for chunk in iter(lambda:f.read(1024*1024),b""):h.update(chunk)
    if h.hexdigest()!=asset.get("sha256"):raise RuntimeError("signed manifest digest mismatch")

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
    status("available" if available else "up_to_date",
           ("存在新版本" if result["signed"] else "存在新版本；签名或本机可信公钥未配置，不允许自动执行") if available else "当前没有更新的正式版本",
           current=current,**result)

def consume(kind):
    src=ROOT/"requests"/kind
    with tempfile.TemporaryDirectory(prefix=".request-",dir=str(ROOT)) as tmp:
        q=pathlib.Path(tmp)/"request"
        try:os.rename(src,q)
        except FileNotFoundError:return None
        with os.fdopen(os.open(q,os.O_RDONLY|os.O_NOFOLLOW),"rb") as f:
            st=os.fstat(f.fileno())
            if not stat.S_ISREG(st.st_mode) or st.st_size>64:raise ValueError("invalid request")
            raw=f.read(65)
        return raw.decode("ascii").strip()

def assert_default_install():
    for p in (INSTALL,BINARY,DATA,DATA/"config.toml"):
        if p.is_symlink() or not p.exists():raise RuntimeError("unsupported installation layout")
    # Existing standalone installer stores config and SQLite data under this one directory.
    # Custom/external storage requires a separate migration/backup plan, never guess.
    config=(DATA/"config.toml").read_text(encoding="utf-8")
    if not re.search(r'^\s*db_mode\s*=\s*["\']sqlite["\']\s*$',config,re.M):
        raise RuntimeError("non-SQLite configuration requires manual migration plan")
    if not re.search(r'^\s*sqlite_path\s*=\s*["\'](?:data/uulink\.db|/opt/uulink/data/uulink\.db)["\']\s*$',config,re.M):
        raise RuntimeError("custom SQLite path requires manual backup plan")
    for parent,dirs,files in os.walk(DATA,followlinks=False):
        for name in dirs+files:
            if pathlib.Path(parent,name).is_symlink():raise RuntimeError("symlinks in data directory require manual backup plan")

def wait_healthy(expected,initialized):
    for _ in range(30):
        try:
            run(["systemctl","is-active","--quiet","uulink"],timeout=5)
            if health().get("version")==expected and health("/api/setup/status").get("initialized")==initialized:
                return True
        except Exception:pass
        time.sleep(1)
    return False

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
        # Service is stopped: SQLite DB, WAL/SHM and config are backed up as one directory.
        shutil.copy2(BINARY,backup/"uulink-server")
        run(["tar","--numeric-owner","-C",str(INSTALL),"-czf",str(backup/"data.tar.gz"),"data"],120)
        run(["tar","-tzf",str(backup/"data.tar.gz")],30)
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
