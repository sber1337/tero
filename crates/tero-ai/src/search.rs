//! Public search only. Never fetch the links returned by the search engine.
use super::redact;
use anyhow::{Result, ensure};
use reqwest::{Client, Url};
use scraper::{Html, Selector};
use std::time::Duration;

pub const ENGINE: &str = "DuckDuckGo";
const ENDPOINT: &str = "https://html.duckduckgo.com/html/";
const MAX_BYTES: usize = 512 * 1024;

pub fn validate(query: &str) -> Result<()> {
    ensure!(
        !query.trim().is_empty()
            && query.chars().count() <= 300
            && !query
                .chars()
                .any(|c| c.is_control()
                    || matches!(c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
            && !query.contains("[hidden]")
            && redact(query) == query,
        "Invalid search query"
    );
    Ok(())
}

pub async fn lookup(query: &str) -> Result<String> {
    lookup_with(query, false).await
}

pub async fn lookup_with(query: &str, server_fault: bool) -> Result<String> {
    validate(query)?;
    let http = Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Tero/1.0")
        .build()?;
    let request = if server_fault {
        http.get("https://api.stackexchange.com/2.3/search/advanced")
            .query(&[
                ("site", "serverfault"),
                ("pagesize", "5"),
                ("sort", "relevance"),
                ("filter", "withbody"),
                ("q", query),
            ])
    } else {
        http.get(ENDPOINT).query(&[("q", query)])
    };
    let mut res = request
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("Search unavailable"))?;
    ensure!(res.status() == 200, "Search HTTP {}", res.status().as_u16());
    let mut bytes = Vec::new();
    while let Some(chunk) = res
        .chunk()
        .await
        .map_err(|_| anyhow::anyhow!("Search interrupted"))?
    {
        ensure!(
            bytes.len() + chunk.len() <= MAX_BYTES,
            "Search response too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    if bytes.starts_with(&[0x1f, 0x8b]) {
        use std::io::Read;
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes.as_slice())
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut out)?;
        ensure!(out.len() <= MAX_BYTES, "Search response too large");
        bytes = out;
    }
    if server_fault {
        parse_server_fault(&bytes, query)
    } else {
        parse(std::str::from_utf8(&bytes)?)
    }
}
// A question may match only in its body. Return one bounded plain-text
// excerpt from the API response, without following any links in the post.
fn matching_excerpt(body: &str, query: &str) -> Option<String> {
    let fragment = Html::parse_fragment(body);
    let text = fragment.root_element().text().collect::<Vec<_>>().join(" ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let terms = query
        .split_whitespace()
        .filter(|s| s.chars().count() >= 3)
        .take(12)
        .map(regex::escape)
        .collect::<Vec<_>>();
    if terms.is_empty() {
        return None;
    }
    let pattern = regex::RegexBuilder::new(&terms.join("|"))
        .case_insensitive(true)
        .build()
        .ok()?;
    let hit = pattern.find_iter(&text).max_by_key(|m| m.len())?;
    let start = text[..hit.start()]
        .char_indices()
        .rev()
        .nth(59)
        .map_or(0, |(i, _)| i);
    let excerpt = text[start..].chars().take(240).collect::<String>();
    validate(&excerpt).ok()?;
    Some(excerpt)
}

fn parse_server_fault(bytes: &[u8], query: &str) -> Result<String> {
    use anyhow::Context;
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let items = value["items"].as_array().context("Search unavailable")?;
    if items.is_empty() {
        return Ok("No search results.".into());
    }
    let mut rows = Vec::new();
    for item in items.iter().take(5) {
        let Some(id) = item["question_id"].as_u64() else {
            continue;
        };
        let Some(title) = item["title"].as_str() else {
            continue;
        };
        let text = Html::parse_fragment(title)
            .root_element()
            .text()
            .collect::<String>();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let text: String = text.chars().take(200).collect();
        if validate(&text).is_err() {
            continue;
        }
        let mut row = format!(
            "[{}] {text}\nhttps://serverfault.com/questions/{id}",
            rows.len() + 1
        );
        if let Some(excerpt) = item["body"]
            .as_str()
            .and_then(|b| matching_excerpt(b, query))
        {
            row.push('\n');
            row.push_str(&excerpt);
        }
        rows.push(row);
    }
    ensure!(!rows.is_empty(), "Search unavailable");
    Ok(rows.join("\n\n"))
}

fn destination(href: &str) -> Option<Url> {
    let mut url = Url::parse(ENDPOINT).ok()?.join(href).ok()?;
    if matches!(
        url.host_str(),
        Some("duckduckgo.com" | "html.duckduckgo.com")
    ) {
        let target = url.query_pairs().find(|(k, _)| k == "uddg")?.1;
        url = Url::parse(&target).ok()?;
    }
    (matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= 512)
        .then_some(url)
}
fn parse(html: &str) -> Result<String> {
    let doc = Html::parse_document(html);
    let results = Selector::parse(".result:not(.result--ad)").unwrap();
    let anchor = Selector::parse("a.result__a").unwrap();
    let excerpt = Selector::parse(".result__snippet").unwrap();
    let clean = |el: scraper::ElementRef<'_>, max: usize| {
        el.text()
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
            .take(max)
            .collect::<String>()
    };
    let mut rows = Vec::new();
    for row in doc.select(&results) {
        let Some(link) = row.select(&anchor).next() else {
            continue;
        };
        let Some(url) = link.value().attr("href").and_then(destination) else {
            continue;
        };
        let title = clean(link, 140);
        if title.is_empty() || rows.iter().any(|s: &String| s.contains(url.as_str())) {
            continue;
        }
        let snippet = row
            .select(&excerpt)
            .next()
            .map(|el| clean(el, 320))
            .unwrap_or_default();
        rows.push(format!("[{}] {title}\n{url}\n{snippet}", rows.len() + 1));
        if rows.len() == 5 {
            break;
        }
    }
    if rows.is_empty() && html.contains("no-results") {
        return Ok("No search results.".into());
    }
    ensure!(!rows.is_empty(), "Search unavailable");
    Ok(redact(&rows.join("\n\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_is_bounded_and_never_fetches_target_urls() {
        let html = r#"<div class="result"><a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.org%2Fa%3Fx%3D1%26y%3D2">A &amp; B</a>
        <a class="result__snippet">The <b>guide</b></a></div>
        <div class="result"><a class="result__a" href="file:///C:/test">File</a></div>
        <div class="result result--ad"><a class="result__a" href="https://ads.example/">Ad</a></div>"#;
        assert_eq!(
            parse(html).unwrap(),
            "[1] A & B\nhttps://example.org/a?x=1&y=2\nThe guide"
        );
        for bad in [
            "",
            "[hidden]",
            "key\nvalue",
            "token=fixture",
            "\u{202e}abc",
            &"a".repeat(301),
        ] {
            assert!(validate(bad).is_err())
        }
        assert!(parse("<html>challenge</html>").is_err());
    }
    // The full client test makes the single live request for this workspace.
    #[test]
    fn empty_results_are_distinct_from_an_unavailable_engine_and_hits_are_unique() {
        assert_eq!(
            parse(r#"<div class="no-results">No matches</div>"#).unwrap(),
            "No search results."
        );
        assert!(parse("<html>Query blocked</html>").is_err());
        let rows = [1, 1, 2, 3, 4, 5, 6]
            .into_iter()
            .map(|i| format!(r#"<div class="result"><a class="result__a" href="https://example.org/doc/{i}">Document {i}</a></div>"#))
            .collect::<String>();
        let hits = parse(&rows).unwrap();
        assert_eq!(hits.matches("https://").count(), 5);
        for i in 1..=5 {
            assert!(hits.contains(&format!("[{i}] Document {i}")));
        }
    }
}

#[test]
fn server_fault_uses_only_numeric_post_links() {
    assert_eq!(
        parse_server_fault(
            br#"{"items":[{"question_id":123,"title":"Q &amp; A","link":"file:///wrong"}]}"#,
            "question"
        )
        .unwrap(),
        "[1] Q & A\nhttps://serverfault.com/questions/123"
    );
    assert!(parse_server_fault(br#"{"error_id":500}"#, "question").is_err());
    assert!(
        parse_server_fault(
            br#"{"items":[{"question_id":42,"title":"token=sample"}]}"#,
            "question"
        )
        .is_err()
    );
}
#[test]
fn server_fault_matches_question_body_without_html_or_secrets() {
    let body = format!(
        "<p>{}</p><pre>systemctl status demo</pre>{}",
        "тест ".repeat(120),
        "a".repeat(300)
    );
    let excerpt = matching_excerpt(&body, "SYSTEMCTL status man page").unwrap();
    assert!(excerpt.contains("systemctl status demo"));
    assert!(excerpt.chars().count() <= 240 && !excerpt.contains('<'));
    assert!(matching_excerpt("systemctl token=sample", "systemctl").is_none());
    assert!(matching_excerpt("unrelated", "systemctl").is_none());
}
#[cfg(feature = "live-ai-tests")]
#[tokio::test]
#[ignore = "One public Server Fault search for systemctl"]
async fn public_server_fault_search() {
    let hits = lookup_with("systemctl", true).await.unwrap();
    assert!(hits.contains("https://serverfault.com/questions/"));
}

#[cfg(feature = "live-ai-tests")]
#[tokio::test]
#[ignore = "One public Server Fault search for systemctl documentation"]
async fn public_server_fault_command_excerpt() {
    let hits = lookup_with("systemctl status man page", true)
        .await
        .unwrap();
    assert!(hits.contains("https://serverfault.com/questions/"));
    assert!(hits.to_lowercase().contains("systemctl"));
}
