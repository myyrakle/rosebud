#!/usr/bin/env python3
"""개발용 가짜 RouterOS REST 서버. 실제 라우터 없이 rosebud 화면을 띄워 볼 때 쓴다.

    python3 scripts/mock/mock_router.py [포트=18080]
    ROUTER_URL=http://127.0.0.1:18080 cargo run      # 계정: admin / admin

- fixtures/<경로의 / 를 __ 로>.json 이 GET 응답이다(예: ip/firewall/filter → ip__firewall__filter.json).
  배열이면 목록, 객체면 단일 설정(system/identity 등).
- GET 쿼리(?a=b&c=d)는 같은 값인 항목만 고른다. PATCH/PUT/DELETE·POST .../set 은 메모리에서만 바뀐다.
- interface/monitor-traffic 은 무작위 속도를 돌려준다. 나머지 POST 명령은 빈 결과.
- 주소는 문서용 대역(192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24)과 사설 대역만 쓴다.
"""
import base64, copy, glob, json, os, random, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qsl, unquote, urlsplit

HERE = os.path.dirname(os.path.abspath(__file__))
DB = {}
for f in glob.glob(os.path.join(HERE, "fixtures", "*.json")):
    DB[os.path.basename(f)[:-5].replace("__", "/")] = json.load(open(f, encoding="utf-8"))
NEXT = [0x100]
AUTH = "Basic " + base64.b64encode(b"admin:admin").decode()


def new_id():
    NEXT[0] += 1
    return "*%X" % NEXT[0]


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def out(self, code, obj=None):
        body = b"" if obj is None else json.dumps(obj, ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        n = int(self.headers.get("content-length") or 0)
        return json.loads(self.rfile.read(n)) if n else {}

    def route(self):
        if self.headers.get("authorization") != AUTH:
            self.out(401, {"error": 401, "message": "Unauthorized"})
            return None
        u = urlsplit(self.path)
        p = unquote(u.path)[len("/rest/"):].strip("/")
        return p, dict(parse_qsl(u.query))

    def find(self, p):
        table, _, rid = p.rpartition("/")
        if rid.startswith("*") and isinstance(DB.get(table), list):
            for r in DB[table]:
                if r.get(".id") == rid:
                    return table, r
        return None, None

    def do_GET(self):
        r = self.route()
        if not r:
            return
        p, q = r
        if p in DB:
            v = DB[p]
            if isinstance(v, list) and q:
                v = [x for x in v if all(x.get(k) == val for k, val in q.items())]
            return self.out(200, v)
        _, rec = self.find(p)
        if rec:
            return self.out(200, rec)
        self.out(200, [])

    def do_PATCH(self):
        r = self.route()
        if not r:
            return
        _, rec = self.find(r[0])
        if not rec:
            return self.out(404, {"error": 404, "message": "Not Found", "detail": "no such item"})
        rec.update({k: str(v) for k, v in self.body().items()})
        self.out(200, rec)

    def do_PUT(self):
        r = self.route()
        if not r:
            return
        rec = {k: str(v) for k, v in self.body().items()}
        rec[".id"] = new_id()
        rec.setdefault("disabled", "false")
        DB.setdefault(r[0], []).append(rec)
        self.out(201, rec)

    def do_DELETE(self):
        r = self.route()
        if not r:
            return
        table, rec = self.find(r[0])
        if not rec:
            return self.out(404, {"error": 404, "message": "Not Found"})
        DB[table].remove(rec)
        self.send_response(204)
        self.end_headers()

    def do_POST(self):
        r = self.route()
        if not r:
            return
        p, _ = r
        b = self.body()
        if p == "interface/monitor-traffic":
            names = str(b.get("interface", "")).split(",")
            return self.out(200, [
                {"name": n, "rx-bits-per-second": str(random.randint(2_000_000, 80_000_000)),
                 "tx-bits-per-second": str(random.randint(300_000, 12_000_000))} for n in names if n])
        if p.endswith("/set"):
            target = p[:-4]
            if ".id" in b or "numbers" in b:
                _, rec = self.find(target + "/" + str(b.pop(".id", b.pop("numbers", ""))))
                if not rec:
                    return self.out(404, {"error": 404, "message": "Not Found", "detail": "no such item"})
                rec.update({k: str(v) for k, v in b.items()})
                return self.out(200, [])
            if isinstance(DB.get(target), dict):
                DB[target].update({k: str(v) for k, v in b.items()})
            return self.out(200, [])
        if p.endswith("/move"):
            table = p[:-5]
            lst = DB.get(table, [])
            ids = str(b.get("numbers", "")).split(",")
            items = [x for x in lst if x[".id"] in ids]
            rest = [x for x in lst if x[".id"] not in ids]
            dest = b.get("destination")
            at = next((i for i, x in enumerate(rest) if x[".id"] == dest), len(rest))
            DB[table] = rest[:at] + items + rest[at:]
            return self.out(200, [])
        if p == "ip/dhcp-server/lease/make-static":
            _, rec = self.find("ip/dhcp-server/lease/" + str(b.get(".id", "")))
            if rec:
                rec["dynamic"] = "false"
            return self.out(200, [])
        if p.endswith("/print"):
            return self.out(200, DB.get(p[:-6], []))
        if p == "ping":
            return self.out(200, [{"seq": str(i), "host": b.get("address", ""), "time": "%dms" % random.randint(3, 40), "status": ""} for i in range(int(b.get("count", 3)))])
        self.out(200, [])


port = int(sys.argv[1]) if len(sys.argv) > 1 else 18080
print("mock RouterOS REST → http://127.0.0.1:%d  (admin/admin, %d fixtures)" % (port, len(DB)))
ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
