#!/usr/bin/env python3
"""Exercise the shared assist controller against an isolated running editor."""
import argparse, importlib.util, json, time
from pathlib import Path
spec=importlib.util.spec_from_file_location("test_mcp",Path(__file__).with_name("test-mcp.py"))
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--url",required=True);p.add_argument("--workspace",default="editor");a=p.parse_args()
    c=module.Client(a.url)
    def cmd(action,arg=""):
        return c.command(a.workspace,action,arg if isinstance(arg,str) else json.dumps(arg))
    def assist(action,**kw):return json.loads(cmd("assist",dict(action=action,**kw)))
    observed=[]
    def wait():
        for _ in range(250):
            state=assist("status")
            assert not state["error"],state
            pointer=json.loads(cmd("agent-pointer","state"));observed.append(pointer)
            if not state["playing"]:return state
            time.sleep(.04)
        raise AssertionError("Replay timed out")
    original=cmd("source")
    try:
        cmd("stop");cmd("new");assist("record",title="Controller regression")
        cmd("add",dict(text="osc~ 220",x=100,y=100,kind="obj"))
        time.sleep(.15)
        cmd("add",dict(text="dac~",x=100,y=200,kind="obj"))
        cmd("connect",{"from":0,"outlet":0,"to":1,"inlet":0})
        cmd("volume","0.21");cmd("mute","true")
        assist("stop");recording=assist("export");expected=json.loads(cmd("snapshot"));expected_source=cmd("source")
        assert len([e for e in recording["events"] if e["action"]!="assist-caption"])==5,recording
        cmd("new");assist("load",recording=recording);assist("play");wait()
        assert cmd("source")==expected_source
        assert any(p.get("visible") and p.get("pointer",{}).get("pressed") for p in observed),"No visible pressed virtual pointer during replay"
        positions={(round(p["pointer"]["x"]),round(p["pointer"]["y"])) for p in observed if p.get("pointer")}
        assert len(positions)>=5,("No animated virtual pointer path",positions)
        assert json.loads(cmd("snapshot"))["ids"]==expected["ids"]
        assist("seek",position_ms=0);assert len(json.loads(cmd("current"))["nodes"])<=1
        assist("play");wait();assert cmd("source")==expected_source
        # Pause must retain position and resume must not duplicate structural edits.
        assist("seek",position_ms=0);assist("play");assist("pause");position=assist("status")["position_ms"];time.sleep(.1);assert assist("status")["position_ms"]==position
        assist("play");wait();assert cmd("source")==expected_source
        bad=dict(recording,events=[dict(at_ms=0,action="javascript",argument="arbitrary code")])
        try:assist("load",recording=bad)
        except RuntimeError:pass
        else:raise AssertionError("Unsafe event accepted")
        # JavaScript console shares the same controller as MCP.
        cmd("javascript",dict(source='console.log("ASSIST_STATUS", pd.assist().events);',run=True,clear=True))
        for _ in range(60):
            output=json.loads(cmd("javascript"))["output"]
            if any("ASSIST_STATUS" in line for line in output):break
            time.sleep(.05)
        else:raise AssertionError(output)
        print(json.dumps(dict(result="passed",events=len(recording["events"]),checks=["record/export/load","visible virtual pointer animation","stable IDs","seek","pause/resume","reject code execution","JavaScript/MCP shared state"])))
    finally:
        assist("stop");cmd("load",original);cmd("stop")
if __name__=="__main__":main()
