#!/usr/bin/env python3
"""Run against an isolated native editor: Source links must keep the dock open."""
import argparse
import json
import time
from importlib.machinery import SourceFileLoader
from pathlib import Path

Client = SourceFileLoader("mcp_test", str(Path(__file__).with_name("test-mcp.py"))).load_module().Client
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--url", required=True)
args = parser.parse_args()
client = Client(args.url)
def command(action, argument=""):
    return client.command("editor", action, argument)

command("stop")
command("chrome", '{"dock_visible":false}')
command("agent-reference", '{"objects":[0]}')
command("agent-pointer", '{"x":50,"y":50}')
for line in (2, 3, 2):
    command("source-line", str(line))
    for delay in (.3, 1., 1.):
        time.sleep(delay)
        dock = json.loads(command("dock"))
        assert dock["open"] and dock["selected_panel"] == "source", dock
        assert json.loads(command("chrome"))["dock_visible"]
    source = json.loads(command("source-line", "state"))
    assert source["line"] == line and source["selected_text"], source
command("clear-console")
time.sleep(.5)
assert json.loads(command("dock"))["open"]
command("dock", '{"open":false}')
time.sleep(.5)
assert not json.loads(command("dock"))["open"]
print("PASS: hidden dock opens at the source line; repeated links and console clearing keep it open; explicit close works")
