"""Check local CLI and MCP declarations without opening a document or starting a bridge."""
import argparse
import json
from pathlib import Path
import subprocess

LANGUAGES = ["zh-CN", "zh-Hant", "en", "fr", "ja", "de", "es"]
TOOLS = "context catalog read changes create change result preview check export save undo cancel".split()


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def query(executable, lang, *args, data=None, status=0):
    result = subprocess.run([str(executable), *args, "--lang", lang], input=data or b"",
                            capture_output=True, timeout=15, check=False)
    require(result.returncode == status, f"{lang} {args} exited with {result.returncode}")
    return result.stdout


def rpc(number, method, **params):
    request = dict(jsonrpc="2.0", method=method, params=params)
    if number is not None:
        request["id"] = number
    return (json.dumps(request) + "\n").encode("utf-8")


def verify(executable, version):
    baseline = None
    descriptions = set()
    for lang in LANGUAGES:
        help_data = json.loads(query(executable, lang, "help", "--json"))
        require(help_data["language"] == lang and sorted(help_data["languages"]) == sorted(LANGUAGES), f"{lang} locales")
        require(help_data["version"] == version and help_data["apiVersion"] == 1, f"{lang} version")
        protocol = help_data["protocolVersion"]
        tools = help_data["tools"]
        require(len(tools) == len(TOOLS) and {t["name"] for t in tools} == {"scidraw_" + name for name in TOOLS},
                f"{lang} tools")
        tools.sort(key=lambda t: t["name"])
        descriptions.add(tuple(t["description"] for t in tools))
        schemas = [(t["inputSchema"], t["outputSchema"], t["annotations"]) for t in tools]
        if baseline is None:
            baseline = schemas
        require(baseline == schemas, f"{lang} changed tool contracts")
        for spec in tools:
            name = spec["name"][len("scidraw_"):]
            schema = json.loads(query(executable, lang, "schema", name, "--json"))
            require(schema == spec["inputSchema"], f"{lang} {name} input")
            require(schema["type"] == spec["outputSchema"]["type"] == "object", f"{lang} {name} schemas")
        # Only service lifecycle, discovery and invalid forms. No live workspace calls.
        messages = [
            rpc(1, "tools/list"),
            rpc(2, "initialize", protocolVersion=protocol, capabilities={},
                clientInfo={"name": "scidraw-package-check", "version": "1"}),
            rpc(None, "notifications/initialized"),
            rpc(3, "tools/list"),
            rpc(4, "tools/call", name="unknown", arguments={}),
            rpc(5, "tools/call", name="scidraw_context", arguments=[]),
            rpc(6, "initialize", protocolVersion=protocol),
            rpc(7, "ping"),
        ]
        answers = [json.loads(line) for line in
                   query(executable, lang, "mcp", "--stdio", data=b"".join(messages)).splitlines()]
        require([item["id"] for item in answers] == list(range(1, 8)), f"{lang} RPC ids")
        require(all(a["jsonrpc"] == "2.0" for a in answers), f"{lang} RPC version")
        server = answers[1]["result"]
        require(server["protocolVersion"] == protocol and server["serverInfo"]["version"] == version,
                f"{lang} server version")
        require(server.get("instructions") and server["instructions"] == help_data.get("instructions"),
                f"{lang} drawing guide")
        listed = sorted(answers[2]["result"]["tools"], key=lambda t: t["name"])
        require(listed == tools, f"{lang} MCP tools")
        require([a["error"]["code"] for a in answers if "error" in a] == [-32002, -32602, -32602, -32602],
                f"{lang} rejected calls")
        require(answers[6]["result"] == {}, f"{lang} ping")
        invalid = json.loads(query(executable, lang, "schema", "missing", "--json", status=2))
        require(invalid["code"] == "INVALID_REQUEST", f"{lang} error code")
        print(f"{lang} {version} CLI + MCP, {len(tools)} tools and rejected forms passed.", flush=True)
    require(len(descriptions) == len(LANGUAGES), "Missing translation set")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    package = json.loads((root / "apps/desktop/package.json").read_text(encoding="utf-8"))
    verify(args.executable.resolve(strict=True), package["version"])
