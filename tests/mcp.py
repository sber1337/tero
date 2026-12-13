"""Exercise the stdio boundary without SSH credentials or an existing Tero grant."""
import json, os, subprocess, secrets
process=subprocess.Popen(["target/release/tero-mcp.exe"],env=dict(os.environ,TERO_AGENT_TOKEN=secrets.token_hex(32)),text=True,encoding="utf-8",stdin=subprocess.PIPE,stdout=subprocess.PIPE)
def send(method,params,num=None):
    req={"jsonrpc":"2.0","method":method,"params":params}
    if num is not None:req['id']=num
    process.stdin.write(json.dumps(req)+"\n")
    process.stdin.flush()
    if num is not None:
        return json.loads(process.stdout.readline())
try:
    info=send("initialize",{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"TeroTest","version":"1"}},1)
    assert 'result' in info,info
    send("notifications/initialized",{})
    tools=send("tools/list",{},2)["result"]["tools"]
    names={t['name'] for t in tools}
    assert len(names)==len(tools) and {"lua.apply","plugins.install","docs.read","terminal.selection"}<=names,tools
    resources=send("resources/list",{},3)["result"]["resources"]
    uris = [r["uri"] for r in resources]
    docs = {"mcp", "lua", "profiles", "plugins", "crimson", "windows-keys", "example"}
    assert len(uris) == len(set(uris)), uris
    assert set(uris) == {"tero://events"} | {f"tero://docs/{name}" for name in docs}, uris
    crimson=send("resources/read",{"uri":"tero://docs/crimson"},6)["result"]["contents"][0]["text"]
    assert 'wallpaper' in crimson and 'actions' in crimson
    doc=send("resources/read",{"uri":"tero://docs/plugins"},5)["result"]["contents"][0]["text"]
    assert "plugins.validate" in doc
    res=send("tools/call",{"name":"servers.list","arguments":{}},4)
    assert 'error' in res or res.get('result',{}).get('isError'), res
    print(f"MCP initialize, {len(tools)} tools, docs and rejection OK")
finally:
    process.stdin.close()
    process.wait(timeout=4)
