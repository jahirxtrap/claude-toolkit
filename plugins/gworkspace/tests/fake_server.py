"""A stand-in MCP server over stdio that leaves a mark when it starts."""
import json
import os
import sys
from pathlib import Path

Path(os.environ["FAKE_MARK"]).write_text("started", encoding="utf-8")
for line in sys.stdin:
    message = json.loads(line)
    method, ident = message.get("method"), message.get("id")
    if method == "notifications/initialized":
        Path(os.environ["FAKE_MARK"]).write_text("initialized", encoding="utf-8")
    if ident is None:
        continue
    params = message.get("params") or {}
    if method == "initialize":
        result = {"protocolVersion": params["protocolVersion"], "capabilities": {"tools": {}},
                  "serverInfo": {"name": "fake", "version": "1"}}
    elif method == "tools/list":
        result = {"tools": [{"name": "live", "inputSchema": {"type": "object"}}]}
    elif method == "tools/call" and params["name"] == "crash":
        sys.exit(1)
    elif method == "tools/call":
        text = f"called {params['name']} as {os.environ.get('USER_GOOGLE_EMAIL', '')}"
        result = {"content": [{"type": "text", "text": text}]}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": ident, "result": result}), flush=True)
