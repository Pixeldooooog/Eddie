"""Controlled language protocol fixture. Never reads or writes project files."""
import json
import sys
import time


def receive():
    size = int(sys.stdin.buffer.readline().split(b":")[1])
    assert sys.stdin.buffer.readline() == b"\r\n"
    return json.loads(sys.stdin.buffer.read(size))


def send(**item):
    data = json.dumps(dict(jsonrpc="2.0", **item), ensure_ascii=False).encode()
    sys.stdout.buffer.write(f"Content-Length: {len(data)}\r\nContent-Type: application/vscode-jsonrpc; charset=utf-8\r\n\r\n".encode())
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()


request = receive()
method = request["method"]
if method == "crash":
    sys.exit(41)
if method == "oversized":
    sys.stdout.buffer.write(b"Content-Length: 999999999\r\n\r\n")
elif method == "malformed":
    sys.stdout.buffer.write(b"Content-Length: 1\r\nContent-Length: 1\r\n\r\n{")
elif method == "sleep":
    time.sleep(3)
elif method == "error":
    send(id=request["id"], error={"code": -32602, "message": "synthetic sensitive error"})
else:
    send(id="run", method="workspace/executeCommand", params={"command": "fixture.invalid"})
    refusal = receive()
    assert refusal["id"] == "run" and refusal["error"]["code"] == -32601
    send(id=82, method="workspace/applyEdit", params={"edit": {"changes": {"file:///outside": []}}})
    assert receive()["result"]["applied"] is False
    send(id=999, result="wrong id")
    for version in [9, 7, None]:
        send(method="textDocument/publishDiagnostics", params={"version": version, "uri": request["params"]["uri"], "diagnostics": []})
    send(id=request["id"], result="正确🍎")
