#!/usr/bin/env python3
"""Protocol and optional live-editor regression checks; standard library only."""
import argparse
import concurrent.futures
import itertools
import json
import time
import urllib.error
import urllib.request

class Client:
    def __init__(self, url):
        self.url, self.session, self.ids = url, None, itertools.count(1)
        self.rpc("initialize", {"protocolVersion":"2025-11-25", "capabilities":{}, "clientInfo":{"name":"gpui-pd-test", "version":"1"}})
        self.rpc("notifications/initialized", notification=True)
    def rpc(self, method, params=None, notification=False, extra_headers=None):
        data = {"jsonrpc":"2.0", "method":method}
        if not notification:
            data["id"] = next(self.ids)
        if params is not None:
            data["params"] = params
        headers = {"Content-Type":"application/json", "Accept":"application/json, text/event-stream", "MCP-Protocol-Version":"2025-11-25"}
        if self.session:
            headers["Mcp-Session-Id"] = self.session
        headers.update(extra_headers or {})
        request = urllib.request.Request(self.url, json.dumps(data).encode(), headers)
        with urllib.request.urlopen(request, timeout=12) as response:
            self.session = response.headers.get("Mcp-Session-Id", self.session)
            body = response.read().decode()
        if notification:
            return None
        if body.startswith("event:") or body.startswith("data:") or body.startswith(":"):
            messages = [json.loads(line[5:].strip()) for line in body.splitlines() if line.startswith("data:") and line[5:].strip()]
            result = next(message for message in messages if message.get("id")==data["id"])
        else:
            result = json.loads(body)
        if "error" in result:
            raise RuntimeError(result["error"])
        return result["result"]
    def tool(self, name, arguments):
        result = self.rpc("tools/call", {"name":name, "arguments":arguments})
        if result.get("isError"):
            raise RuntimeError(result["content"])
        return "\n".join(item["text"] for item in result["content"] if item["type"]=="text")
    def command(self, workspace, action, argument=""):
        return self.tool("pd_command", {"workspace":workspace,"action":action,"argument":argument})

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", required=True)
    parser.add_argument("--workspace", required=True)
    parser.add_argument("--exercise", action="store_true")
    args = parser.parse_args()
    client = Client(args.url)
    tools = client.rpc("tools/list")["tools"]
    assert {"list_workspaces","pd_command"} <= {tool["name"] for tool in tools}
    workspaces = json.loads(client.tool("list_workspaces", {}))
    assert any(item["id"]==args.workspace and item["ready"] for item in workspaces)
    command = lambda action, argument="": client.command(args.workspace, action, argument)
    source = command("source")
    assert source.startswith("#N canvas")
    assert isinstance(json.loads(command("current"))["nodes"], list)
    assert isinstance(json.loads(command("console")), list)
    assert isinstance(json.loads(command("meters")), list)
    assert len(json.loads(command("levels")))==7
    for workspace, action in [("missing-workspace", "title"), (args.workspace, "volume")]:
        try:
            client.command(workspace, action, "invalid")
        except RuntimeError:
            pass
        else:
            raise AssertionError("Invalid request was accepted")
    try:
        client.rpc("tools/list", extra_headers={"Origin":"https://untrusted.example"})
    except urllib.error.HTTPError as error:
        assert error.code==403
    else:
        raise AssertionError("Browser Origin was accepted")
    print("PASS discovery, schema, patch/console/meters/levels inspection, invalid requests, Origin rejection")
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as executor:
        results = list(executor.map(lambda _: command("title"), range(24)))
    assert len(set(results))==1
    print("PASS 24 concurrent requests from eight workers")
    if not args.exercise:
        return
    fixture = """#N canvas 0 0 500 400 12;
#X obj 20 20 r mcp-frequency;
#X obj 20 60 osc~ 220;
#X obj 20 100 *~ 0.1;
#X obj 20 140 dac~;
#X obj 200 20 array define mcp-test-array 32;
#X connect 0 0 1 0;
#X connect 1 0 2 0;
#X connect 2 0 3 0;
#X connect 2 0 3 1;
"""
    try:
        command("stop")
        command("load", fixture)
        command("start")
        command("volume", "0.2")
        command("mute", "false")
        time.sleep(0.25)
        levels = json.loads(command("levels"))
        assert levels[0] and not levels[1] and abs(levels[6]-0.2)<0.001, levels
        assert max(levels[2:4]) > -80, levels
        command("message", json.dumps({"receiver":"mcp-frequency","selector":"float","values":[440]}))
        command("volume", "0.6")
        command("mute", "true")
        time.sleep(0.1)
        levels = json.loads(command("levels"))
        assert levels[1] and abs(levels[6]-0.6)<0.001, levels
        before = len(json.loads(command("current"))["nodes"])
        command("add", json.dumps({"kind":"obj","text":"print mcp-test","x":200,"y":200}))
        assert len(json.loads(command("current"))["nodes"])==before+1
        command("undo")
        assert len(json.loads(command("current"))["nodes"])==before
        command("redo")
        assert len(json.loads(command("current"))["nodes"])==before+1
        command("add", json.dumps({"kind":"obj","text":"mcp_missing_object","x":250,"y":250}))
        deadline = time.monotonic()+3
        while not any("mcp_missing_object" in line for line in json.loads(command("console"))):
            assert time.monotonic()<deadline, "Missing-object error did not reach MCP console"
            time.sleep(0.05)
        command("undo")
        command("clear-console")
        assert json.loads(command("console"))==[]
        command("stop")
        assert not json.loads(command("levels"))[0]
        print("PASS live audio signal, DSP, messages, volume/mute feedback, add/undo/redo, console clearing")
    finally:
        command("stop")
        command("mute", "false")
        command("volume", "1")
        command("load", source)
        command("stop")

if __name__=="__main__":
    main()
