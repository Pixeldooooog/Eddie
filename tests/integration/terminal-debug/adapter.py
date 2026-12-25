"""Deterministic DAP peer. Does not launch or attach to a program."""
import json
import sys

seq = 0
def send(packet):
    global seq
    seq += 1
    raw = json.dumps(dict(packet, seq=seq)).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(raw) + raw)
    sys.stdout.buffer.flush()
    return seq

def receive():
    line = sys.stdin.buffer.readline()
    if not line:
        sys.exit(0)
    assert sys.stdin.buffer.readline() == b"\r\n"
    return json.loads(sys.stdin.buffer.read(int(line.split(b":")[1])))

def reply(msg, body=None):
    send(dict(type="response", request_seq=msg["seq"], command=msg["command"],
              success=True, body=body or {}))

def event(name, **attrs):
    send(dict(type="event", event=name, body=attrs))

while True:
    msg = receive()
    method = msg["command"]
    args = msg.get("arguments", {})
    if method == "initialize":
        reply(msg, {"supportsConfigurationDoneRequest":True,"supportsConditionalBreakpoints":True})
    elif method == "launch":
        launch = msg
        request = send(dict(type="request", command="runInTerminal", arguments={"args":["never-execute"]}))
        response = receive()
        assert response["type"] == "response" and not response["success"] and response["request_seq"] == request
        event("initialized")
    elif method == "setBreakpoints":
        source = args["source"]["path"]
        assert args["breakpoints"] == [{"line":2,"condition":"counter == 7"}]
        reply(msg, {"breakpoints":[{"line":2,"verified":True}]})
    elif method == "configurationDone":
        reply(launch)
        reply(msg)
        event("output", category="telemetry", output="not user output")
        event("output", category="stdout", output="start\n")
        event("stopped", threadId=1, reason="breakpoint")
    elif method == "threads":
        reply(msg, {"threads":[{"name":"entry","id":1}]})
    elif method == "stackTrace":
        reply(msg, {"stackFrames":[{"id":11,"source":{"path":source},"line":2,"column":1,"name":"main"},
                                    {"id":12,"source":{"path":"/outside/file.c"},"line":4,"column":0,"name":"system"}]})
    elif method == "scopes":
        reply(msg, {"scopes":[{"name":"Locals","variablesReference":7}]})
    elif method == "variables":
        assert args["variablesReference"] == 7
        reply(msg, {"variables":[{"name":"counter","value":"7","type":"int","variablesReference":0}]})
    elif method == "evaluate":
        assert args["context"] == "watch" and args["expression"] == "counter"
        reply(msg, {"result":"7","variablesReference":0})
    elif method in ("next","stepIn","stepOut","pause"):
        event("stopped", threadId=1, reason="step")
        reply(msg)
    elif method == "continue":
        reply(msg)
    elif method == "disconnect":
        reply(msg)
        break
    else:
        raise ValueError(method)
