#!/usr/bin/env python3
"""Smoke test of an MCP bundle: `smoke.py <bundle.mcpb>`, on Linux x86-64.

Checks the archive (manifest, both executables, licences), the `server.json` next to the bundle,
and drives the bundled Linux server over stdio the way a client starts it from the manifest.
"""

import hashlib
import json
import os
import pathlib
import select
import subprocess
import sys
import tempfile
import time
import zipfile

SERVER_NAME = "io.github.idaho06/akinocas"
REPLY_TIMEOUT_S = 60
REQUIRED_FILES = (
    "manifest.json",
    "server/akinocas",
    "server/akinocas.exe",
    "licenses/LICENSE",
    "licenses/THIRD-PARTY-NOTICES.html",
    "licenses/ui-fonts/Noto-OFL.txt",
)


def check(condition, message):
    if not condition:
        sys.exit(f"FAILED: {message}")


class Server:
    """A stdio MCP server process, one JSON message per line."""

    def __init__(self, command, cwd):
        self.process = subprocess.Popen(
            command, cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0
        )
        self.buffer = b""
        self.last_id = 0

    def send(self, message):
        self.process.stdin.write((json.dumps({"jsonrpc": "2.0", **message}) + "\n").encode())

    def request(self, method, params):
        self.last_id += 1
        self.send({"id": self.last_id, "method": method, "params": params})
        deadline = time.monotonic() + REPLY_TIMEOUT_S
        while True:
            line, newline, rest = self.buffer.partition(b"\n")
            if newline:
                self.buffer = rest
                reply = json.loads(line)
                if reply.get("id") == self.last_id:
                    check("result" in reply, f"{method}: {reply}")
                    return reply["result"]
                continue
            left = deadline - time.monotonic()
            check(left > 0, f"{method}: no reply in {REPLY_TIMEOUT_S} s")
            if select.select([self.process.stdout], [], [], left)[0]:
                chunk = os.read(self.process.stdout.fileno(), 65536)
                check(chunk, f"{method}: the server closed its output")
                self.buffer += chunk

    def call(self, tool, arguments):
        result = self.request("tools/call", {"name": tool, "arguments": arguments})
        check(not result.get("isError"), f"{tool}: {result}")
        return result["content"][0]["text"]


def check_server_json(bundle, version):
    path = bundle.parent / "server.json"
    server = json.loads(path.read_text())
    check(server["name"] == SERVER_NAME, "server.json: wrong name")
    check(len(server["description"]) <= 100, "server.json: description over 100 characters")
    check(server["version"] == version, "server.json: version differs from the manifest")
    (package,) = server["packages"]
    check(package["registryType"] == "mcpb", "server.json: not an mcpb package")
    check(package["transport"] == {"type": "stdio"}, "server.json: transport is not stdio")
    url = f"https://github.com/idaho06/akinocas/releases/download/v{version}/{bundle.name}"
    check(package["identifier"] == url, f"server.json: identifier is not {url}")
    digest = hashlib.sha256(bundle.read_bytes()).hexdigest()
    check(package["fileSha256"] == digest, "server.json: fileSha256 differs from the bundle")


def main():
    check(len(sys.argv) == 2, "usage: smoke.py <bundle.mcpb>")
    bundle = pathlib.Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as temp:
        root = pathlib.Path(temp, "bundle")
        work = pathlib.Path(temp, "work")
        work.mkdir()
        with zipfile.ZipFile(bundle) as archive:
            names = set(archive.namelist())
            for name in REQUIRED_FILES:
                check(name in names, f"the bundle lacks {name}")
            mode = archive.getinfo("server/akinocas").external_attr >> 16
            check(mode & 0o111, "server/akinocas is not executable in the archive")
            archive.extractall(root)
        (root / "server/akinocas").chmod(0o755)

        manifest = json.loads((root / "manifest.json").read_text())
        version = manifest["version"]
        server = manifest["server"]
        check(server["type"] == "binary", "manifest: server.type is not binary")
        config = server["mcp_config"]
        win32_command = config["platform_overrides"]["win32"]["command"]
        check(win32_command == "${__dirname}/server/akinocas.exe", "manifest: wrong win32 command")
        check(manifest["compatibility"]["platforms"] == ["win32", "linux"], "manifest: platforms")
        check_server_json(bundle, version)

        command = [
            part.replace("${__dirname}", str(root))
            for part in [config["command"], *config["args"]]
        ]
        check(command[1:] == ["--mcp"], "manifest: the arguments are not --mcp")
        mcp = Server([*command, "--headless"], work)
        try:
            hello = mcp.request(
                "initialize",
                {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "smoke", "version": "1"},
                },
            )
            check(hello["serverInfo"]["version"] == version, "initialize: version differs")
            mcp.send({"method": "notifications/initialized"})
            tools = {tool["name"] for tool in mcp.request("tools/list", {})["tools"]}
            check({"simplify", "save"} <= tools, "tools/list: tools are missing")
            answer = mcp.call("simplify", {"expr": "(x^2 - 1)/(x - 1)"})
            check(answer == "x + 1", f"simplify: {answer}")
            mcp.call("save", {"path": "smoke.acas"})
            check((work / "smoke.acas").is_file(), "save: no session file")
        finally:
            mcp.process.kill()
            mcp.process.wait()
    print(f"OK: {bundle.name}")


if __name__ == "__main__":
    main()
