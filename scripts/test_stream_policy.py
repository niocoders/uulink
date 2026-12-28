"""Isolated synthetic HTTP/WebSocket policy integration; no actual remote computer."""
import base64, json, os, pathlib, socket, struct, subprocess, sys, tempfile, time, urllib.parse, urllib.request, urllib.error

binary=pathlib.Path(sys.argv[1]).resolve()

class Ws:
    def __init__(self,port,path,token=None):
        self.s=socket.create_connection(("127.0.0.1",port),timeout=5)
        self.s.settimeout(5)
        key=base64.b64encode(os.urandom(16)).decode()
        auth=f"Authorization: Bearer {token}\r\n" if token else ""
        self.s.sendall((f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n{auth}\r\n").encode())
        head=b""
        while not head.endswith(b"\r\n\r\n"):
            head+=self.read(1)
            assert len(head)<16384
        assert b" 101 " in head.split(b"\r\n",1)[0]
    def read(self,n):
        out=b""
        while len(out)<n:
            b=self.s.recv(n-len(out))
            if not b:raise RuntimeError("unexpected WebSocket close")
            out+=b
        return out
    def frame(self,opcode,data):
        p=bytes([0x80|opcode]);n=len(data)
        if n<126:p+=bytes([0x80|n])
        elif n<65536:p+=bytes([0x80|126])+struct.pack("!H",n)
        else:p+=bytes([0x80|127])+struct.pack("!Q",n)
        key=os.urandom(4);self.s.sendall(p+key+bytes(v^key[i%4] for i,v in enumerate(data)))
    def send(self,o):self.frame(1,json.dumps(o).encode())
    def recv(self):
        while True:
            b,c=self.read(2);op=b&15;n=c&127
            if n==126:n=struct.unpack("!H",self.read(2))[0]
            if n==127:n=struct.unpack("!Q",self.read(8))[0]
            assert not(c&128) and n<1024*1024
            payload=self.read(n)
            if op==9:self.frame(10,payload);continue
            if op!=1:raise AssertionError(f"unexpected opcode {op}")
            return json.loads(payload)
    def close(self):
        try:self.frame(8,struct.pack("!H",1000))
        except OSError:pass
        self.s.close()

with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1",0));port=listener.getsockname()[1]
    env=dict(os.environ,UULINK_CONFIG=str(root/"data"/"config.toml"),UULINK_BIND=f"127.0.0.1:{port}")
    def request(path,body=None,token=None,method=None,expected=200):
        req=urllib.request.Request(f"http://127.0.0.1:{port}"+path,
          data=None if body is None else json.dumps(body).encode(),method=method,
          headers={"Content-Type":"application/json",**({"Authorization":"Bearer "+token} if token else {})})
        try:
            with urllib.request.urlopen(req,timeout=5) as res:status,data=res.status,json.load(res)
        except urllib.error.HTTPError as error:status,data=error.code,json.load(error)
        assert status==expected,(path,status,expected)
        return data
    proc=subprocess.Popen([binary],cwd=root,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    env.pop("UULINK_ALLOW_LEGACY_WS_TOKEN",None)
    host=viewer=viewer2=None
    try:
        for _ in range(100):
            try:request("/api/health");break
            except OSError:
                if proc.poll() is not None:raise RuntimeError("server failed to start")
                time.sleep(.1)
        else:raise RuntimeError("server failed to start")
        request("/api/setup/complete",{"admin_username":"ci-admin","admin_password":"Temporary-Admin-Only123"})
        admin=request("/api/auth/login",{"username":"ci-admin","password":"Temporary-Admin-Only123"})["token"]
        request("/api/admin/users",{"username":"ci-user","password":"Temporary-User-Only123"},admin)
        token=request("/api/auth/login",{"username":"ci-user","password":"Temporary-User-Only123"})["token"]
        policy={"default_fps":90,"default_quality":92,"max_fps":30,"max_quality":70,"max_bitrate_mbps":2}
        result=request("/api/admin/config",policy,admin,"PUT")["stream_policy"]
        assert result=={"default_fps":30,"default_quality":70,"max_fps":30,"max_quality":70,"max_bitrate_mbps":2}
        query=urllib.parse.urlencode({"token":token})
        host=Ws(port,"/ws/host/ci-device",token)
        p=host.recv();assert p["type"]=="stream_policy" and p["policy"]==result
        request("/api/devices/ci-device/control-ticket",{},admin,expected=403)
        request("/api/devices/ci-device/control-ticket",{},expected=401)
        ticket=request("/api/devices/ci-device/control-ticket",{},token)["ticket"]
        control_path="/ws/control/ci-device?"+urllib.parse.urlencode({"ticket":ticket})
        viewer=Ws(port,control_path)
        ready=viewer.recv();assert ready["type"]=="session_ready" and ready["stream_policy"]==result and ready["adaptive_video"] is True and ready["viewer_count"]==1
        assert host.recv()["type"]=="viewer_joined"
        replay=Ws(port,control_path)
        try:assert replay.recv()["type"]=="error"
        finally:replay.close()
        legacy=Ws(port,"/ws/control/ci-device?"+query)
        try:assert legacy.recv()["type"]=="error"
        finally:legacy.close()
        # A controller must not masquerade as the server, nor bypass the configured cap.
        viewer.send({"type":"stream_policy","policy":{"max_fps":120}})
        viewer.send({"type":"viewer_left","viewer_count":0})
        # A fallback request cannot name another viewer; the server binds it to this ticket.
        viewer.send({"type":"p2p_stop","viewer_id":"other-session"})
        fallback=host.recv()
        assert fallback["type"]=="p2p_stop" and fallback["viewer_id"]==ready["viewer_id"],fallback
        # The same authorized WebSocket still carries normal control after P2P fallback.
        viewer.send({"type":"stream_config","fps":18446744073709551615,"quality":999,"scale":500,"bitrate_mbps":999})
        cfg=host.recv();assert cfg["type"]=="stream_config" and (cfg["fps"],cfg["quality"],cfg["scale"],cfg["bitrate_mbps"])==(30,70,1.0,2),cfg
        viewer.send({"type":"stream_config","adaptive":True,"fps":999,"quality":999,"scale":.01,"bitrate_mbps":0})
        cfg=host.recv();assert cfg["adaptive"] is True and (cfg["fps"],cfg["quality"],cfg["scale"],cfg["bitrate_mbps"])==(30,70,.3,1),cfg
        second_ticket=request("/api/devices/ci-device/control-ticket",{},token)["ticket"]
        viewer2=Ws(port,"/ws/control/ci-device?"+urllib.parse.urlencode({"ticket":second_ticket}))
        second_ready=viewer2.recv();assert second_ready["type"]=="session_ready" and second_ready["viewer_count"]==2 and second_ready["viewer_id"]!=ready["viewer_id"]
        join=host.recv();assert join["type"]=="viewer_joined" and join["viewer_count"]==2
        assert viewer.recv()=={"type":"viewer_count","viewer_count":2}
        # Forged lifecycle cannot switch automatic configuration on for shared capture.
        viewer.send({"type":"viewer_count","viewer_count":1})
        viewer.send({"type":"stream_config","adaptive":True,"fps":10,"bitrate_mbps":1})
        viewer.send({"type":"stream_config","fps":20,"quality":60,"scale":.8})
        cfg=host.recv();assert cfg["type"]=="stream_config" and not cfg.get("adaptive") and cfg["fps"]==20,cfg
        viewer2.close();viewer2=None
        left=host.recv();assert left["type"]=="viewer_left" and left["viewer_count"]==1
        assert viewer.recv()=={"type":"viewer_count","viewer_count":1}
        viewer.send({"type":"stream_config","adaptive":True,"fps":10,"bitrate_mbps":1})
        cfg=host.recv();assert cfg["adaptive"] is True and cfg["fps"]==10 and cfg["bitrate_mbps"]==1,cfg
        update=request("/api/admin/config",{"max_fps":20,"max_quality":55,"max_bitrate_mbps":1},admin,"PUT")["stream_policy"]
        assert update["max_fps"]==20 and update["max_quality"]==55 and update["max_bitrate_mbps"]==1
        assert host.recv()["policy"]==update
        assert viewer.recv()["policy"]==update
        viewer.close();viewer=None
        assert host.recv()["type"]=="viewer_left"
        for _ in range(30):
            events=request("/api/admin/audit",token=admin)["events"]
            if sum(e["action"]=="control_disconnected" for e in events)==2:break
            time.sleep(.1)
        session=[e for e in events if e["action"].startswith("control_")]
        assert [e["action"] for e in session]==["control_disconnected","control_disconnected","control_connected","control_connected"],session
        assert all(e["target"]=="ci-device" and e["session_id"] in {ready["viewer_id"],second_ready["viewer_id"]} and e["actor_id"]==2 for e in session)
        request("/api/admin/audit",token=token,expected=403)
    finally:
        if viewer2:viewer2.close()
        if viewer:viewer.close()
        if host:host.close()
        proc.terminate();proc.wait(timeout=10)
print("one-use WS ticket, owner-only issuance, replay/legacy refusal, stream policy propagation, viewer-bound P2P fallback and spoof rejection passed")
