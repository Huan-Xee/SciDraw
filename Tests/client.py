#!/usr/bin/env python3
"""External process for SciDraw's isolated debug GUI handoff, Python 3.9+.

This process only speaks to the shipped CLI and MCP stdio service. The test
window handles the two pairing approvals and GUI gestures. Marker files carry
no document data, session IDs or credentials.
"""
import json
import os
from pathlib import Path
import queue
import re
import select
import subprocess
import sys
import threading
import time

TIMEOUT = 45.0
PROTOCOL = "2025-11-25"


def ensure(condition, message):
    if not condition:
        raise RuntimeError(message)


def remaining(deadline):
    seconds = deadline - time.monotonic()
    if seconds <= 0:
        raise TimeoutError("等待超时")
    return seconds


def elapsed(start):
    return round(1000 * (time.monotonic() - start), 2)


def encode(record):
    return (json.dumps(record, ensure_ascii=False, allow_nan=False) + "\n").encode()


class MCP:
    def __init__(self, cli):
        self.child = subprocess.Popen([str(cli), "mcp", "--stdio"], stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, bufsize=0)
        self.seq = 0
        self.buffer = bytearray()
        if os.name == "nt":
            # Windows select() only accepts sockets, not child-process pipes.
            self.blocks = queue.Queue(maxsize=16)
            self.reader = threading.Thread(target=self.read_pipe, daemon=True)
            self.reader.start()

    def read_pipe(self):
        while True:
            block = os.read(self.child.stdout.fileno(), 16384)
            self.blocks.put(block)
            if not block:
                return

    def close(self):
        self.child.stdin.close()
        try:
            self.child.wait(timeout=2)
        except subprocess.TimeoutExpired:
            self.child.terminate()
            self.child.wait(timeout=2)
        if os.name == "nt":
            self.reader.join(timeout=2)
        self.child.stdout.close()

    def rpc(self, method, params, deadline, notification=False):
        packet = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notification:
            self.seq += 1
            packet["id"] = self.seq
        self.child.stdin.write(encode(packet))
        if notification:
            return
        while b"\n" not in self.buffer:
            if os.name == "nt":
                try:
                    block = self.blocks.get(timeout=remaining(deadline))
                except queue.Empty as error:
                    raise TimeoutError("MCP 等待超时 " + method) from error
            else:
                fd = self.child.stdout.fileno()
                readable, _, _ = select.select([fd], [], [], remaining(deadline))
                ensure(readable, "MCP 等待超时 " + method)
                block = os.read(fd, 16384)
            ensure(block, "MCP 在回执前退出")
            self.buffer.extend(block)
            ensure(len(self.buffer) <= 20 * 1024 * 1024, "MCP 回执过大")
        line, _, self.buffer = self.buffer.partition(b"\n")
        reply = json.loads(line)
        ensure(reply.get("jsonrpc") == "2.0" and reply.get("id") == self.seq
               and "result" in reply, "MCP 协议错误 " + method)
        return reply["result"]

    def start(self):
        deadline = time.monotonic() + TIMEOUT
        init = self.rpc("initialize", {
            "protocolVersion": PROTOCOL,
            "capabilities": {},
            "clientInfo": {"name": "scidraw-local-gui-check", "version": "0.1.0"},
        }, deadline)
        ensure(init.get("protocolVersion") == PROTOCOL, "MCP 协议版本不匹配")
        self.rpc("notifications/initialized", {}, deadline, notification=True)
        tools = self.rpc("tools/list", {}, deadline)["tools"]
        names = [tool["name"] for tool in tools]
        ensure({"scidraw_context", "scidraw_change", "scidraw_check"} <= set(names),
               "工具发现缺少必要操作")
        return names

    def call(self, tool, args, deadline):
        result = self.rpc("tools/call", {"name": "scidraw_" + tool, "arguments": args}, deadline)
        response = result["structuredContent"]
        ensure(json.loads(result["content"][0]["text"]) == response,
               "MCP 两种回执内容不符")
        ensure(result.get("isError") == (response.get("status") == "rejected"),
               "MCP 错误标志不符")
        return response


class Handoff:
    def __init__(self, cli, folder):
        self.cli = cli
        self.folder = folder
        self.started = time.monotonic()
        self.trace = {"protocolVersion": PROTOCOL, "steps": [], "passed": False}
        self.mcp = None

    def mark(self, name):
        (self.folder / name).touch(exist_ok=False)

    def wait(self, name):
        start = time.monotonic()
        while not (self.folder / name).is_file():
            try:
                time.sleep(min(0.05, remaining(start + TIMEOUT)))
            except TimeoutError:
                raise TimeoutError("GUI 未写入 " + name)
        self.trace["steps"].append({"gui": name, "waitMs": elapsed(start)})

    def call(self, tool, args=None, *, mcp=False, deadline=None):
        start = time.monotonic()
        if deadline is None:
            deadline = start + TIMEOUT
        step = {"transport": "MCP" if mcp else "CLI", "tool": tool}
        self.trace["steps"].append(step)
        if mcp:
            response = self.mcp.call(tool, args or {}, deadline)
        else:
            command = [str(self.cli), tool, "--json"]
            if args:
                command.append("--stdin")
            result = subprocess.run(command, input=encode(args) if args else b"",
                                    stdout=subprocess.PIPE, timeout=remaining(deadline))
            step["exit"] = result.returncode
            response = json.loads(result.stdout)
            expected = {"APP_UNAVAILABLE": 6, "PAIRING_REQUIRED": 3,
                        "SELECTION_CHANGED": 4, "REVISION_CONFLICT": 4}.get(response.get("code"))
            if response.get("status") in ("ok", "committed"):
                expected = 0
            if expected is not None:
                ensure(result.returncode == expected, "CLI 退出码不匹配 " + tool)
        step.update({"ms": elapsed(start)})
        for field in ("status", "code", "requestId", "revision", "currentRevision", "baseRevision",
                      "committed", "transactionId", "values", "checks", "changes"):
            if field in response:
                step[field] = response[field]
        return response

    def ready(self, tool, mcp=False):
        deadline = time.monotonic() + TIMEOUT
        while True:
            reply = self.call(tool, mcp=mcp, deadline=deadline)
            if reply.get("status") == "ok":
                return reply
            expected = "APP_UNAVAILABLE" if tool == "doctor" else "PAIRING_REQUIRED"
            ensure(reply.get("code") == expected, tool + " 未就绪 " + str(reply.get("code")))
            time.sleep(min(0.10, remaining(deadline)))

    def context(self, mcp=False):
        context = self.ready("context", mcp)
        ensure(context.get("permission") == "apply", "此隔离测试需要直改权限")
        nodes = [n for n in context["selection"] if n.get("type") == "core.strip"]
        ensure(len(nodes) == 1, "请在合成测试窗口只选中内置采样带")
        strip = nodes[0]
        ensure(strip["params"]["count"] == 25 and strip["params"]["highlight"] == 12,
               "起始采样带不是 25 格、12 深")
        ensure(context["scope"]["nodeIds"] == [strip["id"]], "授权对象范围意外扩大")
        return context, strip["id"]

    @staticmethod
    def change(context, target, name, highlight=10, revision=None):
        return {
            "apiVersion": 1, "requestId": name, "documentId": context["documentId"],
            "baseRevision": context["revision"] if revision is None else revision,
            "mode": "apply", "scope": context["scope"],
            "ops": [
                {"op": "node.setParams", "id": target, "patch": {"highlight": highlight}},
                {"op": "layout.reflow", "targetIds": [target], "preserveManual": True},
            ],
            "checks": ["geometry", "ports", "bounds", "fonts"],
        }

    @staticmethod
    def committed(reply, context, target):
        ensure(reply.get("status") == "committed" and reply.get("committed") is True,
               "未提交修改 " + str(reply.get("code")))
        ensure(reply["revision"] == context["revision"] + 1, "事务没有只增加一个修订")
        values = reply["values"][target]
        ensure((values["count"], values["normal"], values["highlight"]) == (25, 15, 10),
               "修改后不是 15 浅、10 深")
        ensure(reply["diff"]["updated"] == [target], "变更范围不符")
        ensure(not reply["checks"]["errors"], "提交时预检失败")

    def run(self):
        self.ready("doctor")
        ctx, target = self.context()
        request = self.change(ctx, target, "cli-handoff-001")
        first = self.call("change", request)
        self.committed(first, ctx, target)
        for _ in range(2):
            ensure(self.call("change", request) == first, "CLI 重发未返回原回执")
        ensure(self.call("result", {"requestId": request["requestId"]}) == first,
               "按请求 ID 查询的回执不一致")
        check = self.call("check", {"documentId": ctx["documentId"], "revision": first["revision"]})
        ensure(check["status"] == "ok" and not check["checks"]["errors"], "CLI 预检未通过")
        self.mark("cli-ok")
        self.wait("gui-undo")

        self.mcp = MCP(self.cli)
        start = time.monotonic()
        self.trace["mcpTools"] = self.mcp.start()
        self.trace["mcpInitMs"] = elapsed(start)
        restored, same_target = self.context(mcp=True)
        ensure(restored["documentId"] == ctx["documentId"] and same_target == target,
               "桌面撤销后没有保留原工程和对象")
        ensure(restored["revision"] == first["revision"] + 1, "桌面撤销修订异常")
        if os.environ.get("SCIDRAW_TEST_MINIMIZED") == "1":
            self.mark("mcp-ready")
            self.wait("mcp-go")
        update = self.change(restored, target, "mcp-handoff-001")
        second = self.call("change", update, mcp=True)
        self.committed(second, restored, target)
        ensure(second["checks"] == first["checks"] and second["values"] == first["values"],
               "两种传输的检查或数值不一致")
        self.mark("mcp-ok")
        self.wait("gui-move")

        old = self.change(restored, target, "mcp-stale-001", highlight=11, revision=second["revision"])
        failure = self.call("change", old, mcp=True)
        ensure(failure.get("code") == "REVISION_CONFLICT" and failure.get("committed") is False
               and failure["currentRevision"] > second["revision"], "过期请求未显式拒绝")
        changes = self.call("changes", {"documentId": ctx["documentId"], "since": second["revision"]})
        if changes.get("status") == "ok":
            ensure(changes["revision"] == failure["currentRevision"] and changes["changes"],
                   "变更记录没有包含最后的 GUI 修订")
            ensure(changes["changes"][-1]["author"] == "human", "过期请求提交了额外修改")
        else:
            ensure(changes.get("code") == "SELECTION_CHANGED", "CLI 增量查询意外失败")
        self.trace["passed"] = True

    def verify(self):
        try:
            self.run()
        except Exception as problem:
            self.trace["failure"] = type(problem).__name__ + " " + str(problem)
            raise
        finally:
            if self.mcp is not None:
                self.mcp.close()
            self.trace["totalMs"] = elapsed(self.started)
            with (self.folder / "client.json").open("x", encoding="utf-8") as log:
                json.dump(self.trace, log, indent=2, ensure_ascii=False)
                log.write("\n")
            self.mark("done" if self.trace["passed"] else "client-failed")


if __name__ == "__main__":
    ensure(len(sys.argv) == 3, "用法 python3 tests/client.py <scidraw 绝对路径> <隔离测试目录>")
    ensure(re.fullmatch("[A-Za-z0-9-]{1,24}", os.environ.get("SCIDRAW_BRIDGE_INSTANCE", "")),
           "请设置独立的 SCIDRAW_BRIDGE_INSTANCE，避免连接真实工作台")
    executable, work = map(Path, sys.argv[1:])
    ensure(executable.is_absolute() and os.access(executable, os.X_OK), "找不到 scidraw")
    ensure(work.is_absolute() and work.is_dir(), "请先建立独立测试目录")
    for marker in ("cli-ok", "gui-undo", "mcp-ready", "mcp-go", "mcp-ok", "gui-move", "done", "client.json", "client-failed"):
        ensure(not (work / marker).exists(), "测试目录已有信号 " + marker)
    Handoff(executable, work).verify()
