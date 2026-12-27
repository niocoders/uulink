"""Synthetic bootstrap test. Every fixed install path is relocated to a temporary directory.
No real systemctl, chown, root account, network, or UULink service is used.
"""
import os, pathlib, shutil, subprocess, tempfile, unittest

SOURCE=pathlib.Path(__file__).resolve().parent
FAKE=r'''#!/usr/bin/env python3
import json,os,pathlib,subprocess,sys
root=pathlib.Path(os.environ["FIXTURE"]);name=pathlib.Path(sys.argv[0]).name;args=sys.argv[1:]
mode=os.environ["FAIL_MODE"];active=root/"active";drop=root/"etc/systemd/system/uulink.service.d/60-signed-updater.conf"
with (root/"commands.log").open("a") as f:f.write(name+" "+" ".join(args)+"\n")
if name=="systemctl":
    if args[0]=="is-active":sys.exit(0 if active.exists() else 1)
    if args[0]=="show":
        print(root/"opt/uulink" if "WorkingDirectory" in args else "testsvc");sys.exit(0)
    if args[:2]==["stop","uulink"]:active.unlink(missing_ok=True);sys.exit(0)
    if args[:2]==["start","uulink"]:
        if drop.exists() and mode=="start":sys.exit(1)
        active.touch();sys.exit(0)
    if args[0]=="enable" and mode=="watcher":sys.exit(1)
    sys.exit(0)
if name=="curl":
    if not active.exists():sys.exit(1)
    if args[-1].endswith("/api/setup/status"):
        print(json.dumps({"initialized":True,"db_mode":"unknown" if mode=="health" and drop.exists() else "sqlite"}))
    else:print(json.dumps({"version":"0.4.0"}))
    sys.exit(0)
if name=="id":
    if args==["-u"]:print("0")
    elif args[:1]==["-u"]:print("1001")
    elif args[:1]==["-gn"]:print("testsvc")
    sys.exit(0)
if name=="stat" and args[:2]==["-c","%u"]:print("0");sys.exit(0)
if name=="install":
    rest=[]
    while args:
        a=args.pop(0)
        if a in ("-o","-g"):args.pop(0)
        else:rest.append(a)
    os.execv("/usr/bin/install",["install",*rest])
if name=="chown":
    if mode=="chown":
        (root/"opt/uulink/data/uulink.db").write_bytes(b"attempted change")
        sys.exit(1)
    sys.exit(0)
if name=="tar" and mode=="backup" and "-czf" in args:sys.exit(1)
if name=="sleep":sys.exit(0)
if name=="useradd":raise AssertionError("synthetic user must already exist")
os.execv("/usr/bin/"+name,[name,*args])
'''

class BootstrapTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.keys=tempfile.TemporaryDirectory()
        key=pathlib.Path(cls.keys.name)/"key.pem";cls.pub=key.with_name("public.pem")
        subprocess.run(["openssl","genpkey","-algorithm","RSA","-pkeyopt","rsa_keygen_bits:2048","-out",str(key)],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        subprocess.run(["openssl","pkey","-in",str(key),"-pubout","-out",str(cls.pub)],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    @classmethod
    def tearDownClass(cls):cls.keys.cleanup()

    def exercise(self,mode,apply=True):
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp)
            install=root/"opt/uulink";data=install/"data";data.mkdir(parents=True)
            (data/"config.toml").write_text('db_mode = "sqlite"\nsqlite_path = "data/uulink.db"\n')
            (data/"uulink.db").write_bytes(b"original database");(install/"uulink-server").write_bytes(b"original server")
            (root/"active").touch();(root/"commands.log").touch()
            commands=root/"commands";commands.mkdir()
            runner=commands/"mock";runner.write_text(FAKE);runner.chmod(0o755)
            for name in ("systemctl","curl","id","stat","install","chown","tar","sleep","useradd"):(commands/name).symlink_to(runner)
            script=(SOURCE/"install-server-updater.sh").read_text()
            for prefix in ("/opt/uulink","/etc/uulink","/etc/systemd/system","/usr/local/libexec","/var/lib/uulink-updater","/var/backups/uulink"):
                script=script.replace(prefix,str(root/prefix.lstrip("/")))
            fixture=root/"install-server-updater.sh";fixture.write_text(script)
            shutil.copyfile(SOURCE/"uulink-upgrade-worker.py",root/"uulink-upgrade-worker.py")
            env=dict(os.environ,FIXTURE=str(root),FAIL_MODE=mode,PATH=str(commands)+":"+os.environ["PATH"],PYTHONDONTWRITEBYTECODE="1")
            cmd=["bash",str(fixture),"--public-key",str(self.pub)]
            if apply:cmd.append("--apply")
            result=subprocess.run(cmd,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=90)
            output=result.stdout;log=(root/"commands.log").read_text()
            self.assertEqual(result.returncode,0 if mode=="success" else 1,output)
            self.assertTrue((root/"active").exists(),output)
            self.assertEqual((data/"uulink.db").read_bytes(),b"original database")
            self.assertEqual((install/"uulink-server").read_bytes(),b"original server")
            enabled=root/"var/lib/uulink-updater/enabled";drop=root/"etc/systemd/system/uulink.service.d/60-signed-updater.conf"
            self.assertEqual(enabled.exists(),apply and mode=="success")
            self.assertEqual(drop.exists(),apply and mode=="success")
            if not apply:
                self.assertNotIn("systemctl stop uulink",log);self.assertIn("Dry run complete",output);return
            if mode=="success":self.assertTrue(list((root/"var/backups/uulink").glob("*/data.tar.gz")))
            else:
                self.assertIn("Original configuration restored",output)
                self.assertFalse((root/"usr/local/libexec/uulink-upgrade-worker.py").exists())
                if mode in ("chown","start","health","watcher"):self.assertTrue(list(install.glob("data.failed.bootstrap.*")),output)

    def test_dry_run(self):self.exercise("success",False)
    def test_success(self):self.exercise("success")
    def test_backup_failure_restarts_original(self):self.exercise("backup")
    def test_chown_failure_restores_data(self):self.exercise("chown")
    def test_start_failure_restores(self):self.exercise("start")
    def test_health_failure_restores(self):self.exercise("health")
    def test_watcher_failure_restores(self):self.exercise("watcher")

if __name__=="__main__":unittest.main()
