"""In-memory LSP fixture for Eddie. No shell, network or filesystem I/O."""
import json
import sys
import time


def read():
    line = sys.stdin.buffer.readline()
    if not line:
        sys.exit(0)
    size = int(line.split(b":")[1])
    assert sys.stdin.buffer.readline() == b"\r\n"
    return json.loads(sys.stdin.buffer.read(size))


def send(**body):
    data = json.dumps(dict(jsonrpc="2.0", **body), ensure_ascii=False).encode()
    sys.stdout.buffer.write(f"Content-Length: {len(data)}\r\n\r\n".encode() + data)
    sys.stdout.buffer.flush()


def changed(text, item):
    if "range" not in item:
        return item["text"]
    rows = text.encode().splitlines(keepends=True) + [b""]

    def offset(point):
        return sum(map(len, rows[:point["line"]])) + point["character"]

    before = text.encode()[:offset(item["range"]["start"])]
    after = text.encode()[offset(item["range"]["end"]):]
    return before.decode() + item["text"] + after.decode()


mode = sys.argv[1]
opened = {}
saved = []
while True:
    req = read()
    method, params = req["method"], req.get("params") or {}
    doc = params.get("textDocument", {})
    uri = doc.get("uri")
    if method == "initialize":
        assert params["capabilities"]["workspace"]["applyEdit"] is False
        assert params["rootUri"].startswith("file:///")
        assert params["workspaceFolders"][0]["uri"] == params["rootUri"]
        caps = dict(positionEncoding="utf-8" if mode != "bad" else "utf-7",
                    textDocumentSync={"openClose": True, "change": 1 if mode == "full" else 2,
                                      "save": {"includeText": True}},
                    definitionProvider=True, typeDefinitionProvider={}, referencesProvider=True,
                    completionProvider={}, hoverProvider=True, diagnosticProvider={},
                    documentSymbolProvider=True, callHierarchyProvider=True, implementationProvider=True,
                    documentFormattingProvider=True, renameProvider=True, codeActionProvider=True)
        send(id=req["id"], result={"capabilities": caps})
    elif method == "initialized":
        continue
    elif method in ("textDocument/didOpen", "textDocument/didChange"):
        if method.endswith("didOpen"):
            assert uri not in opened
            opened[uri] = doc
        else:
            assert opened[uri]["version"] < doc["version"]
            change, = params["contentChanges"]
            assert ("range" in change) == (mode != "full")
            opened[uri].update(text=changed(opened[uri]["text"], change), version=doc["version"])
        pos = {"line": 0, "character": 0}
        for v in (doc["version"], doc["version"] - 1):
            diagnostic = {"message": str(v), "range": {"start": pos, "end": pos}}
            send(method="textDocument/publishDiagnostics",
                 params=dict(uri=uri, diagnostics=[diagnostic], version=v))
    elif method == "textDocument/didSave":
        assert params["text"] == opened[uri]["text"]
        saved.append(uri)
    elif method == "textDocument/didClose":
        del opened[uri]
    elif method == "inspect":
        send(id=req["id"], result={"documents": list(opened.values()), "saved": len(saved)})
    elif method == "pause":
        time.sleep(3)
        send(id=req["id"], result=None)
    elif method == "textDocument/diagnostic":
        send(id=req["id"], result={"kind": "full", "items": []})
    elif method in ("textDocument/definition", "textDocument/typeDefinition",
                    "textDocument/references", "textDocument/implementation"):
        if params["position"] == {"line": 0, "character": 0}:
            start = {"line": 0, "character": 0}
            send(id=req["id"], result=[{"uri": uri.rsplit("/", 1)[0] + "/other.go",
                                        "range": {"start": start, "end": start}}])
            continue
        assert params["position"] == {"line": 0, "character": 4}
        span = {"start": {"line": 0, "character": 4}, "end": {"line": 0, "character": 7}}
        send(id=req["id"], result=[{"targetUri": uri, "targetSelectionRange": span},
                                    {"uri": "file:///outside", "range": span}])
    elif method == "textDocument/documentSymbol":
        span = {"start": {"line": 0, "character": 4}, "end": {"line": 0, "character": 7}}
        send(id=req["id"], result=[{"name": "outer", "selectionRange": span,
                                   "children": [{"name": "内", "range": span}]}])
    elif method == "textDocument/hover":
        send(id=req["id"], result={"contents": [{"value": "<b>literal</b>"}, "第二段"]})
    elif method == "textDocument/completion":
        start = {"line": 0, "character": 4}
        edit = {"range": {"start": start, "end": start}, "newText": "可用"}
        send(id=req["id"], result={"items": [
            {"label": "可用", "textEdit": edit}, {"label": "danger", "command": {"command": "skip"}},
            {"label": "snippet", "insertTextFormat": 2}, {"label": "extra", "additionalTextEdits": [edit]},
            {"label": "bad", "insertText": "a\nb"}]})
    elif method == "textDocument/prepareCallHierarchy":
        send(id=req["id"], result=[{"uri": uri, "name": "method"}])
    elif method.startswith("callHierarchy/"):
        s = {"line": 0, "character": 4}
        send(id=req["id"], result=[{key: {"uri": params["item"]["uri"], "name": key,
                                   "range": {"start": s, "end": s}} for key in ("to", "from")}])
    elif method in ("textDocument/rename", "textDocument/formatting", "textDocument/codeAction"):
        name = params.get("newName", "updated")
        a = {"line": 0, "character": 0}
        b = {"line": 0, "character": 7}
        edit = {"range": {"start": a, "end": b}, "newText": name}
        other = uri.rsplit("/", 1)[0] + "/other.go"
        if method.endswith("formatting"):
            send(id=req["id"], result=[edit])
        elif method.endswith("codeAction"):
            send(id=req["id"], result=[
                {"title": "plain", "edit": {"changes": {uri: [edit]}}},
                {"title": "bad", "command": {"command": "unknown"}},
                {"title": "both", "edit": {}, "command": {"command": "never"}}])
        else:
            original = opened[uri]["version"]
            version = original - 1 if name == "stale" else original
            entries = [{"textDocument": {"uri": uri, "version": version},
                        "edits": [edit, edit] if name == "overlap" else [edit]}]
            if name == "resource":
                entries.append({"kind": "delete", "uri": uri})
            elif name != "partial":
                entries.append({"textDocument": {
                    "uri": "file:///outside.go" if name == "escape" else other,
                    "version": opened[other]["version"]}, "edits": [edit]})
            send(id=req["id"], result={"documentChanges": entries})
    elif method == "shutdown":
        send(id=req["id"], result=None)
    elif method == "exit":
        break
    else:
        send(id=req["id"], error={"code": -32601, "message": "unsupported"})
