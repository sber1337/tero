use super::*;
const DIR: &str = "cd \"$HOME/.tero/";
fn name(id: &str) -> Result<()> {
    ensure!(
        id.starts_with("tero-") && id.len() == 15 && id[5..].bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid project name"
    );
    Ok(())
}
pub fn register(id: &str, cmd: &str, file: &str) -> Result<String> {
    name(id)?;
    if file == "custom" {
        return Ok(cmd.into());
    }
    let kind = if file == "Dockerfile" {
        "image"
    } else {
        "compose"
    };
    Ok(format!(
        "{cmd}\nprintf '%s\\n' {kind} > .git/tero-installed"
    ))
}
pub fn manage(id: &str, kind: &str, action: &str) -> Result<String> {
    name(id)?;
    ensure!(matches!(kind, "compose" | "image"), "Invalid project type");
    let base = format!(
        "set -eu\n{DIR}{id}\"\ntest \"$(cat .git/tero-installed)\" = '{kind}'\ntest -z \"$(git status --porcelain --ignored)\""
    );
    let compose = format!("docker compose -p {id}");
    let cmd = match (kind, action) {
        (_, "review") => String::from(
            "export GIT_TERMINAL_PROMPT=0\nexport GIT_SSH_COMMAND='ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o IdentitiesOnly=yes -i ~/.ssh/tero_read'\ngit fetch -q --depth 1 origin HEAD\ngit rev-parse FETCH_HEAD\ngit --no-pager diff --no-ext-diff HEAD FETCH_HEAD",
        ),
        ("compose", "status") => format!("{compose} ps"),
        ("compose", "logs") => format!("{compose} logs --tail 100"),
        ("compose", "remove") => format!("{compose} down\nrm .git/tero-installed"),
        ("compose", "purge") => format!("{compose} down --volumes\nrm .git/tero-installed"),
        ("compose", "start" | "stop" | "restart") => format!("{compose} {action}"),
        ("image", "status") => format!("docker inspect --format '{{{{.State.Status}}}}' {id}"),
        ("image", "logs") => format!("docker logs --tail 100 {id}"),
        ("image", "remove") => format!("docker rm -f {id}\nrm .git/tero-installed"),
        ("image", "start" | "stop" | "restart") => format!("docker {action} {id}"),
        _ => anyhow::bail!("Unsupported project operation"),
    };
    Ok(format!("{base}\n{cmd}"))
}
pub fn update(id: &str, kind: &str, sha: &str) -> Result<String> {
    name(id)?;
    ensure!(
        sha.len() == 40 && sha.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid revision"
    );
    let cmd = match kind {
        "image" => {
            format!("docker build -t {id} .\ndocker rm -f {id}\ndocker run -d --name {id} {id}")
        }
        "compose" => format!("docker compose -p {id} up -d --build"),
        _ => anyhow::bail!("Unknown format"),
    };
    Ok(format!(
        "set -eu\n{DIR}{id}\"\ntest -z \"$(git status --porcelain --ignored)\"\ntest \"$(git rev-parse FETCH_HEAD)\" = '{sha}'\ngit checkout --detach {sha}\n{cmd}"
    ))
}
#[test]
fn validate() {
    assert!(manage("tero-../../etc", "compose", "start").is_err());
    assert!(manage("tero-1234567890", "compose", "rm").is_err());
    assert!(
        !manage("tero-1234567890", "compose", "remove")
            .unwrap()
            .contains("--volumes")
    );
    assert!(update("tero-1234567890", "compose", "bad").is_err());
}
