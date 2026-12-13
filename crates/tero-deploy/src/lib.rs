mod project;
use anyhow::{Result, ensure};
pub use project::{manage, register, update};
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
pub fn recipe(name: &str) -> Result<String> {
    Ok(match name{
 "git"|"docker"=>format!("if [ \"$(id -u)\" = 0 ]; then set -- sh; else set -- sudo -n sh; fi\n\"$@\" -s -- {name} <<'TERO_INSTALL'\n{}\nTERO_INSTALL",include_str!("../../../recipes/install.sh").replace('\r',"")),
 "gitea"=>"docker volume create tero-gitea && docker run -d --name tero-gitea --restart unless-stopped -v tero-gitea:/var/lib/gitea -p 127.0.0.1:3000:3000 -p 127.0.0.1:2222:2222 docker.gitea.com/gitea:1.24-rootless".into(),
 "deploy-key"=>r#"set -eu; mkdir -p "$HOME/.ssh"; key="$HOME/.ssh/tero_read"; test -f "$key" || ssh-keygen -q -t ed25519 -N '' -f "$key"; cat "$key.pub""#.into(),
 _=>anyhow::bail!("Unknown recipe")
 })
}
pub fn preview(url: &str, reference: &str, id: &str) -> Result<String> {
    ensure!(
        (url.starts_with("https://") && !url.contains('@') || url.starts_with("git@"))
            && url
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".@/:-_".contains(c)),
        "Invalid repository URL"
    );
    ensure!(
        !reference.starts_with('-')
            && reference
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "./_-".contains(c)),
        "Invalid ref"
    );
    valid(id)?;
    let branch = if reference.is_empty() {
        String::new()
    } else {
        format!("--branch {}", quote(reference))
    };
    Ok(format!(
        r#"set -eu
umask 077
mkdir -p "$HOME/.tero"
cd "$HOME/.tero"
export GIT_TERMINAL_PROMPT=0
export GIT_SSH_COMMAND='ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o IdentitiesOnly=yes -i ~/.ssh/tero_read'
git -c advice.detachedHead=false clone -q --depth 1 {branch} -- {url} {id}
cd {id}
git rev-parse HEAD
for file in compose.yaml compose.yml docker-compose.yaml docker-compose.yml Dockerfile; do
 if test -f "$file" && ! test -L "$file"; then echo "$file"; test "$(wc -c < "$file")" -le 65536 || {{ echo "Configuration exceeds 64 KiB" >&2; exit 1; }}; cat "$file"; exit; fi
done
echo custom"#,
        url = quote(url)
    ))
}
fn valid(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty()
            && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            && !id.starts_with('-'),
        "Invalid project"
    );
    Ok(())
}
pub fn apply(id: &str, sha: &str, file: &str, custom: &str) -> Result<String> {
    valid(id)?;
    ensure!(
        sha.len() == 40 && sha.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid revision"
    );
    let cmd = match file {
        "Dockerfile" => format!("docker build -t {id} . && docker run -d --name {id} {id}"),
        "compose.yaml" | "compose.yml" | "docker-compose.yaml" | "docker-compose.yml" => {
            format!("docker compose -p {id} -f {file} up -d --build")
        }
        "custom" if !custom.trim().is_empty() => custom.into(),
        _ => anyhow::bail!("Build command required"),
    };
    Ok(format!(
        "set -eu\ncd \"$HOME/.tero/{id}\"\ntest \"$(git rev-parse HEAD)\" = '{sha}'\ntest -z \"$(git status --porcelain --ignored)\"\n{cmd}"
    ))
}
#[test]
fn input() {
    assert!(preview("file:///etc", "main", "svc").is_err());
    assert!(preview("https://git.test/a", "-x", "svc").is_err());
    assert!(apply("a", "123", "Dockerfile", "").is_err());
}
