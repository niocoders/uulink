"""Synthetic trusted-proxy hop and WebSocket regression for host-only grants.
No real remote device, no external TLS termination; the HTTP client here simulates
a loopback reverse proxy's internal (already TLS-terminated) request.
"""
import base64,json,os,pathlib,socket,struct,subprocess,sys,tempfile,time,urllib.request,urllib.error,urllib.parse

BINARY=pathlib.Path(sys.argv[1]).resolve()
HOST="desk.test:9443"
ORIGIN="https://"+HOST
GENERATION="a"*32
ADMIN_PW="Synthetic-admin-123!"
USER_PW="Synthetic-owner-123!"
DEV="grant-device"

class WS:
    def __init__(self,port,path,auth=None,proxy=False,expected=101,host=HOST):
        self.s=socket.create_connection(("127.0.0.1",port),timeout=5)
        self.s.settimeout(5)
        key=base64.b64encode(os.urandom(16)).decode()
        headers=f"Authorization: {auth}\r\n" if auth else ""
        if proxy:headers+="X-Forwarded-Proto: https\r\n"
        authority=host if proxy else f"127.0.0.1:{port}"
        self.s.sendall((f"GET {path} HTTP/1.1\r\nHost: {authority}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n{headers}\r\n").encode())
        head=b""
        while not head.endswith(b"\r\n\r\n"):
            head+=self.read(1)
            assert len(head)<16384
        code=int(head.split(b" ",2)[1]);assert code==expected,(path,expected,code)
        if expected!=101:self.s.close()
    def read(self,n):
        out=b""
        while len(out)<n:
            b=self.s.recv(n-len(out))
            if not b:raise EOFError()
            out+=b
        return out
    def frame(self,opcode,data):
        p=bytes([0x80|opcode]);n=len(data)
        if n<126:p+=bytes([0x80|n])
        elif n<65536:p+=bytes([0x80|126])+struct.pack("!H",n)
        else:p+=bytes([0x80|127])+struct.pack("!Q",n)
        key=os.urandom(4);self.s.sendall(p+key+bytes(v^key[i%4] for i,v in enumerate(data)))
    def recv(self):
        while True:
            b,c=self.read(2);op=b&15;n=c&127
            if n==126:n=struct.unpack("!H",self.read(2))[0]
            if n==127:n=struct.unpack("!Q",self.read(8))[0]
            assert not(c&128) and n<1024*1024
            payload=self.read(n)
            if op==9:self.frame(10,payload);continue
            if op==8:raise EOFError()
            if op!=1:raise AssertionError(f"unexpected opcode {op}")
            return json.loads(payload)
    def expect_closed(self):
        deadline=time.monotonic()+8
        while time.monotonic()<deadline:
            try:self.recv()
            except (EOFError,ConnectionResetError,BrokenPipeError):return
        raise AssertionError("host grant session remained open")
    def close(self):
        try:self.frame(8,struct.pack("!H",1000))
        except (OSError,ValueError):pass
        self.s.close()

with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1",0));port=listener.getsockname()[1]
    base=f"http://127.0.0.1:{port}"
    env=dict(os.environ,UULINK_CONFIG=str(root/"data"/"config.toml"),UULINK_BIND=f"127.0.0.1:{port}")
    env.pop("UULINK_ALLOW_LEGACY_WS_TOKEN",None);env.pop("UULINK_UPDATE_DIR",None)
    env.update(UULINK_HOST_GRANTS_ORIGIN=ORIGIN,UULINK_HOST_GRANTS_GENERATION=GENERATION)
    def request(path,body=None,token=None,method=None,expected=200,proxy=False,special=None,host=HOST):
        headers={"Content-Type":"application/json"}
        if token:headers["Authorization"]="Bearer "+token
        if special:headers["Authorization"]="UULinkHost "+special
        if proxy:headers.update({"Host":host,"X-Forwarded-Proto":"https"})
        req=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),method=method,headers=headers)
        try:
            with urllib.request.urlopen(req,timeout=6) as res:
                status,data=res.status,json.load(res)
                if "token" in data and path.endswith("/host-grant"):assert res.headers["Cache-Control"]=="no-store"
        except urllib.error.HTTPError as e:status,data=e.code,json.load(e)
        assert status==expected,(path,status,expected)
        return data
    def launch():
        p=subprocess.Popen([BINARY],cwd=root,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        for _ in range(100):
            try:request("/api/health");return p
            except OSError:
                if p.poll() is not None:break
                time.sleep(.1)
        p.terminate();p.wait(timeout=10);raise RuntimeError("synthetic service startup failed")
    def register(token,device=DEV):
        request("/api/devices/register",{"device_id":device,"name":"Synthetic host"},token)
    def login(name,pw):return request("/api/auth/login",{"username":name,"password":pw})["token"]
    def wait_offline(token):
        for _ in range(100):
            devices=request("/api/devices",token=token)["devices"]
            if not any(d["device_id"]==DEV and d["online"] for d in devices):return
            time.sleep(.05)
        raise AssertionError("revoked host still online")
    path="/api/devices/"+DEV+"/host-grant"
    ws_path="/ws/host/"+DEV
    payload={"password":USER_PW,"confirmed_local":True}
    def issue(token):return request(path,payload,token,proxy=True)["token"]
    def reject_secret(secret,device=DEV):
        w=WS(port,"/ws/host/"+device,"UULinkHost "+secret,proxy=True)
        try:assert w.recv()["type"]=="error"
        finally:w.close()
    p=launch();sockets=[]
    try:
        request("/api/setup/complete",{"admin_username":"ci-admin","admin_password":ADMIN_PW})
        admin=login("ci-admin",ADMIN_PW)
        owner_id=request("/api/admin/users",{"username":"ci-owner","password":USER_PW},admin)["user"]["id"]
        owner=login("ci-owner",USER_PW);register(owner);register(owner,"other-device")
        request(path,payload,owner,expected=403) # real direct plain HTTP cannot mint
        request(path,payload,owner,expected=403,proxy=True,host="wrong.example:9443")
        request(path,{"password":USER_PW,"confirmed_local":False},owner,expected=400,proxy=True)
        request(path,{"password":"incorrect","confirmed_local":True},owner,expected=401,proxy=True)
        request(path,{"password":ADMIN_PW,"confirmed_local":True},admin,expected=403,proxy=True)
        first=issue(owner)
        request("/api/auth/me",token=first,expected=401)
        request("/api/devices/"+DEV+"/control-ticket",{},special=first,proxy=True,expected=401)
        WS(port,ws_path,"UULinkHost "+first,expected=403)
        q=WS(port,ws_path+"?token="+urllib.parse.quote(first))
        try:assert q.recv()["type"]=="error" # not a query/account bearer
        finally:q.close()
        reject_secret(first,"other-device")
        h=WS(port,ws_path,"UULinkHost "+first,proxy=True);sockets.append(h)
        assert h.recv()["type"]=="stream_policy"
        request("/api/devices/"+DEV+"/control-ticket",{},admin,expected=403)
        request("/api/devices/"+DEV+"/rdp-tunnel",{},owner,expected=403)
        ticket=request("/api/devices/"+DEV+"/control-ticket",{},owner)["ticket"]
        v=WS(port,"/ws/control/"+DEV+"?ticket="+ticket);sockets.append(v)
        assert v.recv()["type"]=="session_ready";assert h.recv()["type"]=="viewer_joined"
        second=issue(owner);assert first!=second # replacement cancels a live old grant and controller
        h.expect_closed();v.expect_closed();wait_offline(owner)
        reject_secret(first)
        request(path+"/revoke-self",{},proxy=True,special=first,expected=401)
        h2=WS(port,ws_path,"UULinkHost "+second,proxy=True);sockets.append(h2)
        assert h2.recv()["type"]=="stream_policy"
        request(path,None,admin,method="DELETE",expected=403)
        request(path+"/revoke-self",{},special=second,expected=403)
        assert request(path+"/revoke-self",{},special=second,proxy=True)["revoked"]
        h2.expect_closed();wait_offline(owner);reject_secret(second)
        third=issue(owner)
        endpoint=f"/api/admin/users/{owner_id}/policy"
        request(endpoint,{"action":"disable"},admin);request(endpoint,{"action":"enable"},admin)
        reject_secret(third)
        owner=login("ci-owner",USER_PW)
        fourth=issue(owner)
        assert request(path,None,owner,method="DELETE")["revoked"]
        reject_secret(fourth)
        fifth=issue(owner)
        request("/api/devices/"+DEV,None,owner,method="DELETE");register(owner)
        reject_secret(fifth)
        sixth=issue(owner)
        audit=request("/api/admin/audit",token=admin)["events"]
        assert any(e["action"]=="host_grant_issued" and e["target"]==DEV for e in audit)
        assert all(secret not in json.dumps(audit) for secret in (first,second,third,fourth,fifth,sixth))
    finally:
        for w in sockets:w.close()
        p.terminate();p.wait(timeout=10)
    # Rotating the out-of-DB generation after restoration revokes all prior grants,
    # even if an old DB snapshot contains a once-valid digest.
    env["UULINK_HOST_GRANTS_GENERATION"]="b"*32
    p=launch()
    try:
        reject_secret(sixth)
        owner=login("ci-owner",USER_PW);seventh=issue(owner)
        valid=WS(port,ws_path,"UULinkHost "+seventh,proxy=True)
        try:assert valid.recv()["type"]=="stream_policy"
        finally:valid.close()
    finally:p.terminate();p.wait(timeout=10)
    env.pop("UULINK_HOST_GRANTS_ORIGIN")
    p=launch()
    try:
        owner=login("ci-owner",USER_PW)
        request(path,payload,owner,proxy=True,expected=403)
        WS(port,ws_path,"UULinkHost "+seventh,proxy=True,expected=403)
        manual=WS(port,ws_path,"Bearer "+owner)
        try:assert manual.recv()["type"]=="stream_policy" # plain manual HTTP still supported
        finally:manual.close()
    finally:p.terminate();p.wait(timeout=10)
print("host-only grants: default disabled, owner/password, HTTPS proxy gate, scope isolation, replacement/revocation, live WS close, account/device/generation invalidation passed")
