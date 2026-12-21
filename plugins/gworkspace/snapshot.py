"""Write snapshot.json: what the pinned server answers to initialize and to its lists, with markers."""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SNAPSHOT = ROOT / "snapshot.json"
FILLED = ("USER_GOOGLE_EMAIL",)
PROTOCOL = "2025-06-18"
LISTS = {"tools": "tools/list", "prompts": "prompts/list", "resources": "resources/list"}
TEMPLATES = "resources/templates/list"
VERSIONS = "import json; from mcp_types.version import HANDSHAKE_PROTOCOL_VERSIONS as v; print(json.dumps(v))"


def versions(argv: list[str], env: dict[str, str]) -> list[str]:
    interpreter = argv[: argv.index("python") + 1]
    done = subprocess.run([*interpreter, "-I", "-c", VERSIONS], capture_output=True, text=True, env=env, check=True)
    return json.loads(done.stdout)


def command() -> tuple[list[str], dict[str, str]]:
    spec = json.loads((ROOT / ".mcp.json").read_text(encoding="utf-8"))["mcpServers"]["workspace"]
    child = spec["args"][spec["args"].index("--") + 1 :]
    child = [arg.replace("${CLAUDE_PLUGIN_ROOT}", str(ROOT)) for arg in child]
    env = {key: value for key, value in spec["env"].items() if "${user_config." not in value}
    env.update({name: "${" + name + "}" for name in FILLED})
    return child, {**os.environ, **env}


class Session:
    def __init__(self, argv: list[str], env: dict[str, str]):
        self.process = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env, text=True,
                                        encoding="utf-8")
        self.next_id = 0

    def request(self, method: str, params: dict | None = None) -> dict:
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params or {}})
        while True:
            answer = json.loads(self.process.stdout.readline())
            if answer.get("id") == self.next_id:
                if "error" in answer:
                    raise RuntimeError(f"{method}: {answer['error']}")
                return answer["result"]

    def send(self, message: dict) -> None:
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def listing(self, method: str, key: str) -> list:
        items, cursor = [], None
        while True:
            page = self.request(method, {"cursor": cursor} if cursor else {})
            items += page[key]
            cursor = page.get("nextCursor")
            if not cursor:
                return items

    def close(self) -> None:
        self.process.stdin.close()
        self.process.wait()


def main() -> int:
    argv, env = command()
    session = Session(argv, env)
    try:
        hello = {"protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": {"name": "snapshot", "version": "1"}}
        initialize = session.request("initialize", hello)
        session.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        capabilities = initialize.get("capabilities", {})
        snapshot = {"filled": list(FILLED), "versions": versions(argv, env), "initialize": initialize}
        for capability, method in LISTS.items():
            if capability in capabilities:
                snapshot[method] = {capability: session.listing(method, capability)}
        if "resources" in capabilities:
            snapshot[TEMPLATES] = {"resourceTemplates": session.listing(TEMPLATES, "resourceTemplates")}
    finally:
        session.close()
    SNAPSHOT.write_text(json.dumps(snapshot, indent=2, ensure_ascii=False), encoding="utf-8", newline="\n")
    print(f"{SNAPSHOT.name}: {len(snapshot['tools/list']['tools'])} tools")
    return 0


if __name__ == "__main__":
    sys.exit(main())
