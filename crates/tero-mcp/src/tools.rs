use rmcp::model::Tool;
use serde_json::json;

pub const DOCS: &[(&str, &str, &str)] = &[
    ("mcp", "MCP.md", include_str!("../../../docs/MCP.md")),
    (
        "lua",
        "LUA-AGENTS.md",
        include_str!("../../../docs/LUA-AGENTS.md"),
    ),
    (
        "profiles",
        "PROFILES.md",
        include_str!("../../../PROFILES.md"),
    ),
    (
        "plugins",
        "PLUGINS.md",
        include_str!("../../../docs/PLUGINS.md"),
    ),
    (
        "crimson",
        "crimson.plugin.lua",
        include_str!("../../../config/crimson.plugin.lua"),
    ),
    (
        "windows-keys",
        "windows-keys.plugin.lua",
        include_str!("../../../config/windows-keys.plugin.lua"),
    ),
    (
        "example",
        "tiles.lua",
        include_str!("../../../config/tiles.lua"),
    ),
];

pub fn document(id: &str) -> Option<(&'static str, &'static str)> {
    DOCS.iter().find(|x| x.0 == id).map(|x| (x.1, x.2))
}

pub const TOOLS: &[(&str, &str, &str)] = &[
    ("servers.list", "List granted hosts", ""),
    ("servers.inspect", "Cached metrics", "host"),
    ("services.list", "Running services", "host"),
    (
        "services.logs",
        "Request recent service logs",
        "host service",
    ),
    ("ssh.execute", "Request a command", "host command"),
    ("presets.run", "Run a saved preset", "host name"),
    (
        "deploy.preview",
        "Preview an installation recipe",
        "host recipe",
    ),
    (
        "deploy.apply",
        "Request Git, Docker or Gitea installation",
        "host recipe",
    ),
    ("events.list", "Read monitoring events", ""),
    ("docs.list", "List offline documentation and examples", ""),
    (
        "docs.read",
        "Download a bundled document as text. Use id mcp, lua, profiles, plugins, crimson, windows-keys (terminal shortcuts and dialogs) or example",
        "id",
    ),
    (
        "access.inspect",
        "Check this key's permissions before requesting changes",
        "",
    ),
    (
        "sessions.list",
        "List open terminal IDs on granted hosts without their contents",
        "",
    ),
    (
        "terminal.selection",
        "Request only the selected text from a granted session. Requires user approval",
        "host session",
    ),
    (
        "lua.read",
        "Request the current profile source and revision. Requires user approval",
        "",
    ),
    (
        "lua.validate",
        "Check a Lua profile without applying it. See docs.read lua",
        "source",
    ),
    (
        "lua.apply",
        "Propose a new active profile based on the revision from lua.read. Requires approval. Keeps the old file",
        "revision source",
    ),
    (
        "plugins.list",
        "List installed Tero extensions, enabled layers and revisions",
        "",
    ),
    (
        "plugins.read",
        "Request an extension's Lua source and revision. Requires approval",
        "id",
    ),
    (
        "plugins.validate",
        "Validate a Lua plugin with UI theme, terminal styling, wallpapers, actions, terminal shortcuts, prompts and notices. See docs.read plugins and windows-keys",
        "source",
    ),
    (
        "plugins.install",
        "Propose a plugin. Use revision new to create, or its current revision to update. Requires approval",
        "revision source",
    ),
    (
        "plugins.remove",
        "Request removal of the given plugin revision. Requires approval",
        "id revision",
    ),
];

pub fn known(name: &str) -> bool {
    TOOLS.iter().any(|t| t.0 == name)
}

pub(super) fn tools() -> Vec<Tool> {
    TOOLS.iter().map(|&(name,desc,args)|{
        let names=args.split_whitespace().collect::<Vec<_>>();
        let mut props=serde_json::Map::new();
        for n in &names{props.insert(n.to_string(),json!({"type":"string"}));}
        let schema=json!({"type":"object","properties":props,"required":names,"additionalProperties":false});
        Tool::new(name,desc,schema.as_object().unwrap().clone())
    }).collect()
}
