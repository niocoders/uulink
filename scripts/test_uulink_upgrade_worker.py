"""Hermetic tests: use synthetic files and test-specific ephemeral signatures, never systemctl/production."""
import hashlib, importlib.util, json, os, pathlib, pwd, subprocess, tempfile, unittest
from unittest.mock import patch
spec=importlib.util.spec_from_file_location("worker", pathlib.Path(__file__).with_name("uulink-upgrade-worker.py"))
w=importlib.util.module_from_spec(spec);spec.loader.exec_module(w)

class UpgradeTests(unittest.TestCase):
    def test_strict_versions(self):
        self.assertEqual(w.version("0.4.12"),(0,4,12))
        for bad in ("0.04.1","0.4.1;id","v0.4.1","../0.4.1","0.4.1-rc1",""):
            with self.assertRaises(ValueError):w.version(bad)

    def test_real_signature_and_digest(self):
        with tempfile.TemporaryDirectory() as d:
            p=pathlib.Path(d); key=p/"private.pem";pub=p/"public.pem";b=p/"server";m=p/"latest.json";s=p/"latest.json.sig"
            subprocess.run(["openssl","genpkey","-algorithm","RSA","-pkeyopt","rsa_keygen_bits:2048","-out",str(key)],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            subprocess.run(["openssl","pkey","-in",str(key),"-pubout","-out",str(pub)],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            body=b"\x7fELF-synthetic-package";b.write_bytes(body)
            m.write_text(json.dumps({"version":"0.4.2","tag":"v0.4.2","server_linux_x64":{"filename":w.ASSET,"size":len(body),"sha256":hashlib.sha256(body).hexdigest(),"url":w.DOWNLOAD+"/v0.4.2/"+w.ASSET}}))
            subprocess.run(["openssl","dgst","-sha256","-sign",str(key),"-out",str(s),str(m)],check=True)
            with patch.object(w,"KEY",pub),patch.object(w,"trusted_key",return_value=True):
                w.verify_package(b,m,s,"0.4.2")
                with self.assertRaises(RuntimeError):w.verify_package(b,m,s,"0.4.3")
                b.write_bytes(body[:-1]+b'x')
                with self.assertRaises(RuntimeError):w.verify_package(b,m,s,"0.4.2")
                b.write_bytes(body);m.write_text(m.read_text()+" ") 
                with self.assertRaises(subprocess.CalledProcessError):w.verify_package(b,m,s,"0.4.2")

    def test_archive_detects_content_change(self):
        with tempfile.TemporaryDirectory() as d:
            root=pathlib.Path(d);data=root/"data";data.mkdir();(data/"uulink.db").write_bytes(b"before")
            archive=root/"backup.tar.gz"
            subprocess.run(["tar","-C",str(root),"-czf",str(archive),"data"],check=True)
            with patch.multiple(w,DATA=data,INSTALL=root):
                w.verify_archive(archive)
                (data/"uulink.db").write_bytes(b"changed")
                with self.assertRaises(RuntimeError):w.verify_archive(archive)
    def test_check_refuses_unverified_manifest(self):
        with tempfile.TemporaryDirectory() as d:
            root=pathlib.Path(d)
            release={"latest":"0.4.2","signed":True,"notes":"candidate"}
            with patch.object(w,"ROOT",root),patch.object(w,"health",return_value={"version":"0.4.1"}),patch.object(w,"release",return_value=release),patch.object(w,"fetch"),patch.object(w,"verify_manifest",side_effect=RuntimeError("invalid")):
                w.check()
            state=json.loads((root/"status.json").read_text())
            self.assertEqual(state["state"],"available");self.assertFalse(state["signed"])
    def test_symlink_request_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            root=pathlib.Path(d);(root/"requests").mkdir();source=root/"outside";source.write_text("0.4.2")
            (root/"requests/apply").symlink_to(source)
            with patch.object(w,"ROOT",root):
                with self.assertRaises(OSError):w.consume("apply")
                self.assertEqual(source.read_text(),"0.4.2")
                (root/"requests/apply").write_text("0.4.2\n")
                self.assertEqual(w.consume("apply"),"0.4.2")

    def exercise(self, success):
        with tempfile.TemporaryDirectory() as d:
            root=pathlib.Path(d);inst=root/"install";inst.mkdir();data=inst/"data";data.mkdir()
            binary=inst/"uulink-server";binary.write_bytes(b"old")
            (data/"config.toml").write_text('db_mode = "sqlite"\nsqlite_path = "data/uulink.db"\n')
            (data/"uulink.db").write_bytes(b"old database")
            new=root/"candidate";new.write_bytes(b"new")
            def fake_run(args,timeout=30):
                if args[0] in ("systemctl","restorecon"):return
                return w_real(args,timeout)
            def fake_health(path="/api/health"):
                return {"version":"0.4.1"} if path=="/api/health" else {"initialized":True,"db_mode":"sqlite"}
            def fake_wait(expected,initialized):
                if expected=="0.4.2":
                    (data/"uulink.db").write_bytes(b"new database")
                    return success
                return True
            w_real=w.run
            with patch.multiple(w,ROOT=root,INSTALL=inst,DATA=data,BINARY=binary,BACKUPS=root/"backups"),patch.object(w,"trusted_install",return_value=True),patch.object(w,"run",side_effect=fake_run),patch.object(w,"health",side_effect=fake_health),patch.object(w,"wait_healthy",side_effect=fake_wait),patch.object(w.os,"sync"):
                w.apply_binary(new,"0.4.2")
            state=json.loads((root/"status.json").read_text())["state"]
            self.assertEqual(state,"succeeded" if success else "rolled_back")
            self.assertEqual(binary.read_bytes(),b"new" if success else b"old")
            self.assertEqual((data/"uulink.db").read_bytes(),b"new database" if success else b"old database")
            self.assertTrue(list((root/"backups").glob("*/data.tar.gz")))
    def test_success_and_backup(self):self.exercise(True)
    def test_failed_health_rollback_preserves_database(self):self.exercise(False)

    def exercise_db_cutover(self, success):
        with tempfile.TemporaryDirectory() as d:
            root=pathlib.Path(d);inst=root/"install";inst.mkdir();data=inst/"data";data.mkdir()
            binary=inst/"uulink-server";binary.write_bytes(b"old binary")
            config=data/"config.toml";config.write_text("sqlite");config.chmod(0o600)
            user=pwd.getpwuid(os.getuid()).pw_name
            def fake_command(args,**kw):
                if args[0]=="systemctl":return user.encode()
                if args[0]=="runuser":
                    config.write_text("postgres")
                    return json.dumps({"verified":True,"target":"postgres","users":2,"devices":1}).encode()
                raise AssertionError("Unexpected command")
            def fake_health(path):
                mode=config.read_text()
                return {"initialized":True,"db_mode":mode if mode=="sqlite" or success else "unknown"}
            with patch.multiple(w,ROOT=root,INSTALL=inst,DATA=data,BINARY=binary,BACKUPS=root/"backups"),patch.object(w,"trusted_install",return_value=True),patch.object(w,"run"),patch.object(w.subprocess,"check_output",side_effect=fake_command),patch.object(w,"health",side_effect=fake_health),patch.object(w.time,"sleep"):
                w.migrate_database(json.dumps({"engine":"postgres","profile":"testdb","backup_confirmed":False}))
            state=json.loads((root/"db-status.json").read_text())
            self.assertEqual(state["state"],"succeeded" if success else "rolled_back")
            self.assertEqual(config.read_text(),"postgres" if success else "sqlite")
            self.assertTrue(list((root/"backups").glob("*/config.toml")))
    @unittest.skipIf(os.getuid()==0,"test requires unprivileged synthetic service user")
    def test_database_switch_health(self):self.exercise_db_cutover(True)
    @unittest.skipIf(os.getuid()==0,"test requires unprivileged synthetic service user")
    def test_database_failed_health_restores_config(self):self.exercise_db_cutover(False)

if __name__=="__main__":unittest.main()
