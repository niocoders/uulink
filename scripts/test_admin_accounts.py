"""Isolated HTTP account lifecycle regression; synthetic data only."""
import json, os, pathlib, socket, subprocess, sys, tempfile, time, urllib.request, urllib.error

binary = pathlib.Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = pathlib.Path(tmp)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    env = dict(os.environ, UULINK_CONFIG=str(root/"data"/"config.toml"), UULINK_BIND=f"127.0.0.1:{port}")
    env.pop("UULINK_UPDATE_DIR", None)
    def request(path, code, body=None, token=None):
        req=urllib.request.Request(f"http://127.0.0.1:{port}"+path,
            data=None if body is None else json.dumps(body).encode(),
            headers={"Content-Type":"application/json", **({"Authorization":"Bearer "+token} if token else {})})
        try:
            with urllib.request.urlopen(req, timeout=4) as response:
                status, data = response.status, json.load(response)
        except urllib.error.HTTPError as e:
            status, data = e.code, json.load(e)
        assert status==code,(path,status,code)
        return data
    def launch():
        proc=subprocess.Popen([binary],cwd=root,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        for _ in range(100):
            try:
                request("/api/health",200)
                return proc
            except OSError:
                if proc.poll() is not None: break
                time.sleep(.1)
        proc.terminate()
        proc.wait(timeout=10)
        raise RuntimeError("isolated server startup failed")
    def stop(proc):
        proc.terminate();proc.wait(timeout=10)
    def login(name,password,code=200):
        return request("/api/auth/login",code,{"username":name,"password":password}).get("token")
    admin_pw="Temporary-Admin-Only123"
    user_pw="Temporary-User-Only123"
    new_pw="Temporary-Changed-Only123"
    proc=launch()
    try:
        request("/api/setup/complete",200,{"admin_username":"ci-admin","admin_password":admin_pw})
        admin=login("ci-admin",admin_pw)
        create={"username":"ci-user","password":user_pw}
        request("/api/admin/users",401,create)
        user_id=request("/api/admin/users",200,create,admin)["user"]["id"]
        token=login("ci-user",user_pw)
        request("/api/admin/users",403,{"username":"cannot-create","password":user_pw},token)
        endpoint=f"/api/admin/users/{user_id}/policy"
        request("/api/admin/users/1/policy",403,{"action":"disable"},admin)
        request(endpoint,200,{"action":"disable"},admin)
        request("/api/auth/me",401,token=token)
        login("ci-user",user_pw,401)
        request(endpoint,200,{"action":"enable"},admin)
        request("/api/auth/me",401,token=token) # re-enable never revives old token
        fresh=login("ci-user",user_pw)
        request("/api/auth/me",200,token=fresh)
        request(endpoint,200,{"action":"reset_password","password":new_pw},admin)
        request("/api/auth/me",401,token=fresh)
        login("ci-user",user_pw,401)
        new_token=login("ci-user",new_pw)
        request("/api/auth/me",200,token=new_token)
        request("/api/admin/audit",403,token=new_token)
        request("/api/admin/audit?before=0",400,token=admin)
        request(endpoint,200,{"action":"disable"},admin)
        request("/api/admin/audit",401)
        events=request("/api/admin/audit?limit=2",200,token=admin)
        assert len(events["events"])==2 and events["next_before"]
        assert events["events"][0]["action"]=="account_disabled"
        older=request("/api/admin/audit?limit=100&before="+str(events["next_before"]),200,token=admin)
        assert {x["action"] for x in older["events"]}=={"account_enabled","account_disabled","account_created"}
        assert all(x["actor_id"]==1 and x["target"]==str(user_id) for x in events["events"]+older["events"])
        assert all(pw not in json.dumps(events)+json.dumps(older) for pw in (admin_pw,user_pw,new_pw))
    finally:
        stop(proc)
    proc=launch()
    try:
        login("ci-user",new_pw,401)
        request("/api/auth/me",401,token=new_token)
        admin=login("ci-admin",admin_pw)
        request(endpoint,200,{"action":"enable"},admin)
        request("/api/auth/me",401,token=new_token)
        request("/api/auth/me",200,token=login("ci-user",new_pw))
        assert len(request("/api/admin/audit",200,token=admin)["events"])==6
    finally:
        stop(proc)
print("isolated admin/account lifecycle and persisted revocation passed")
