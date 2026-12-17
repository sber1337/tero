use anyhow::{Result, bail, ensure};
use tero_deploy::quote;
pub const DISCOVER: &str = r#"if command -v journalctl >/dev/null; then
printf 'journal\nkernel\n'
systemctl list-units --type=service --no-legend --no-pager --plain 2>/dev/null | awk '$1~/\.service$/{print "unit:"$1}' | head -200
fi
for f in /var/log/auth.log /var/log/secure /var/log/syslog /var/log/messages /var/log/*.log /var/log/{nginx,apache2,httpd,postgresql,mysql,redis}/*.log /var/log/*/*.log; do
[ -f "$f" ] && [ -r "$f" ] && printf 'file:%s\n' "$f"
done | sort -u | head -200
docker ps --format 'docker:{{.Names}}' 2>/dev/null | head -100"#;
pub fn command(source: &str, since: i64, until: i64) -> Result<String> {
    ensure!(
        since >= 0
            && until >= 0
            && (until == 0 || until >= since)
            && source.len() <= 1024
            && !source.chars().any(char::is_control),
        "Invalid log range"
    );
    let range = |prefix: &str| {
        format!(
            "{}{}",
            if since == 0 {
                String::new()
            } else {
                format!(" --since={prefix}{since}")
            },
            if until == 0 {
                String::new()
            } else {
                format!(" --until={prefix}{until}")
            }
        )
    };
    let mut extra = String::new();
    if let Some((kind, value)) = source.split_once(':') {
        if kind == "file" {
            ensure!(
                value.starts_with('/') && !value.split('/').any(|p| p == ".."),
                "Absolute log path required"
            );
            return Ok(format!("tail -n 500 -- {} | tail -c 262144", quote(value)));
        }
        ensure!(
            !value.is_empty()
                && !value.starts_with('-')
                && value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.@-".contains(c)),
            "Invalid service"
        );
        match kind {
            "unit" => extra = format!(" -u {}", quote(value)),
            "docker" => {
                return Ok(format!(
                    "docker logs --tail 500{} {} 2>&1 | tail -c 262144",
                    range(""),
                    quote(value)
                ));
            }
            _ => bail!("Source"),
        }
    } else {
        match source {
            "journal" => (),
            "kernel" => extra = " -k".into(),
            _ => bail!("Source"),
        }
    }
    Ok(format!(
        "journalctl --no-pager -o short-iso -n 500{}{} | tail -c 262144",
        extra,
        range("@")
    ))
}
pub fn level(text: &str) -> &'static str {
    let t = text.to_lowercase();
    for (level, patterns) in [
        ("CRITICAL", &["critical", "panic", "fatal", "emerg"][..]),
        ("ERROR", &["error", "failed", "denied", "exception"][..]),
        ("WARN", &["warn", "invalid user", "timeout"][..]),
    ] {
        if patterns.iter().any(|s| t.contains(s)) {
            return level;
        }
    }
    "INFO"
}
pub fn archive_command(source: &str, previous: &str) -> Result<String> {
    let tail = command(source, 0, 0)?;
    if let Some(path) = source.strip_prefix("file:") {
        let cursor = previous.strip_prefix("file-v1:").unwrap_or("{}");
        ensure!(cursor.len() < 1024, "Log cursor");
        let script = include_str!("read_file.py").replace('\r', "");
        return Ok(format!(
            "if command -v python3 >/dev/null; then python3 -I -c {} {} {}; else {tail}; fi",
            quote(&script),
            quote(path),
            quote(cursor)
        ));
    }
    if source.starts_with("docker:") {
        return Ok(tail);
    }
    let selector = if source == "kernel" {
        " -k".to_owned()
    } else {
        source
            .strip_prefix("unit:")
            .map(|u| format!(" -u {}", quote(u)))
            .unwrap_or_default()
    };
    let base = format!(
        "journalctl --no-pager -o json --output-fields=MESSAGE,SYSLOG_IDENTIFIER{selector}"
    );
    let first = format!("{base} -n 500 | tail -c 262144");
    if let Some(cursor) = previous.strip_prefix("journal-v1:") {
        ensure!(
            cursor.len() <= 1024 && !cursor.chars().any(char::is_control),
            "Journal cursor"
        );
        Ok(format!(
            "({base} --after-cursor={} 2>/dev/null || {first}) | head -n 500 | head -c 262144",
            quote(cursor)
        ))
    } else {
        Ok(first)
    }
}
pub fn archive_batch(source: &str, previous: &str, data: &str) -> Result<(String, String)> {
    if source.starts_with("file:") && data.starts_with("{\"cursor\": {") {
        let v: serde_json::Value = serde_json::from_str(data)?;
        ensure!(
            v["cursor"]["offset"].is_u64() && v["cursor"].to_string().len() < 1024,
            "Log cursor"
        );
        let text = v["text"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Log text"))?;
        return Ok((format!("file-v1:{}", v["cursor"]), text.into()));
    }
    let mut cursor = None;
    let mut lines = Vec::new();
    if !source.starts_with("file:") && !source.starts_with("docker:") {
        for line in data.lines().take(500) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            let Some(mark) = v["__CURSOR"].as_str() else {
                continue;
            };
            ensure!(
                !mark.is_empty() && mark.len() <= 1024 && !mark.chars().any(char::is_control),
                "Journal cursor"
            );
            cursor = Some(format!("journal-v1:{mark}"));
            let msg = v["MESSAGE"]
                .as_str()
                .unwrap_or("[binary]")
                .replace(['\r', '\n'], " ");
            lines.push(format!(
                "{} {} {}",
                v["__REALTIME_TIMESTAMP"].as_str().unwrap_or(""),
                v["SYSLOG_IDENTIFIER"].as_str().unwrap_or(""),
                msg
            ));
        }
    }
    if let Some(mark) = cursor {
        return Ok((mark, lines.join("\n")));
    }
    if previous.starts_with("journal-v1:") {
        return Ok((previous.into(), String::new()));
    }
    let old = previous.strip_prefix("tail-v1:").unwrap_or(previous);
    let text = new_lines(old, data).join("\n");
    Ok((format!("tail-v1:{data}"), text))
}
#[test]
fn cursors() {
    let event = r#"{"__CURSOR":"s=abc;i=123","MESSAGE":"started"}"#;
    let (cursor, value) = archive_batch("journal", "", event).unwrap();
    assert!(value.ends_with("started"));
    let cmd = archive_command("unit:nginx.service", &cursor).unwrap();
    assert!(cmd.contains("--after-cursor="));
    assert_eq!(
        archive_batch("journal", &cursor, "").unwrap(),
        (cursor, String::new())
    );
    let (cursor, text) =
        archive_batch("file:/log", "", r#"{"cursor": {"offset": 1}, "text": "a"}"#).unwrap();
    assert_eq!(text, "a");
    assert!(
        archive_command("file:/log", &cursor)
            .unwrap()
            .contains("offset")
    );
}
pub fn event(text: &str) -> &'static str {
    if text.contains("Accepted password") || text.contains("Accepted publickey") {
        "login"
    } else if text.contains("Failed password") || text.contains("Invalid user") {
        "rejected"
    } else if text.contains("Started ") || text.contains("Restarting ") {
        "restart"
    } else {
        ""
    }
}
pub fn filter(q: &str, regex: bool) -> Result<regex::Regex> {
    ensure!(q.len() <= 1024, "Search");
    Ok(
        regex::RegexBuilder::new(&if regex { q.into() } else { regex::escape(q) })
            .case_insensitive(true)
            .size_limit(1024 * 1024)
            .build()?,
    )
}
pub fn new_lines<'a>(previous: &str, current: &'a str) -> Vec<&'a str> {
    let a: Vec<_> = previous.lines().rev().take(500).collect();
    let b: Vec<_> = current.lines().take(500).collect();
    let overlap = (1..=a.len().min(b.len()))
        .rev()
        .find(|&n| a[..n].iter().rev().eq(&b[..n]))
        .unwrap_or(0);
    b[overlap..].to_vec()
}
#[test]
fn logs() {
    assert!(command("unit:x;ls", 0, 0).is_err());
    assert!(command("file:/var/log/x", 0, 0).is_ok());
    assert_eq!(new_lines("a\nb", "b\nb\nc"), ["b", "c"]);
    assert_eq!(new_lines("a\nb", "x"), ["x"]);
    assert_eq!(event("sshd: Accepted publickey"), "login");
    assert_eq!(level("kernel panic"), "CRITICAL")
}
