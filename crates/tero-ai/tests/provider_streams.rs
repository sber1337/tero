//! Exercise the real HTTP client without sending prompts or keys to providers.
use anyhow::Result;
use serde_json::{Value, json};
use tero_ai::{Config, PROVIDERS, Tools, Turn};
use tero_policy::Mode;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

async fn exchange(provider: &str, action: bool) -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let cfg = Config {
        url: format!("http://{}/v1", listener.local_addr()?),
        provider: provider.into(),
        model: "fixture".into(),
        key: "fixture".into(),
        ..Default::default()
    };
    let args = json!({"operation":"metrics","value":""});
    let text = "Готово";
    let (path, header, events) = match provider {
        "OpenAI" => (
            "responses",
            "authorization: bearer fixture",
            vec![
                if action {
                    json!({"type":"response.function_call_arguments.done","arguments":args.to_string()})
                } else {
                    json!({"type":"response.output_text.delta","delta":text})
                },
                json!({"type":"response.completed","response":{"usage":{"total_tokens":12}}}),
            ],
        ),
        "Anthropic" => (
            "messages",
            "x-api-key: fixture",
            vec![
                json!({"type":"message_start","message":{"usage":{"input_tokens":8}}}),
                if action {
                    json!({"type":"content_block_delta","delta":{"partial_json":args.to_string()}})
                } else {
                    json!({"type":"content_block_delta","delta":{"text":text}})
                },
                json!({"type":"message_delta","usage":{"output_tokens":4}}),
                json!({"type":"message_stop"}),
            ],
        ),
        "Gemini" => {
            let part = if action {
                json!({"functionCall":{"name":"server","args":args}})
            } else {
                json!({"text":text})
            };
            (
                "models/fixture:streamGenerateContent?alt=sse",
                "x-goog-api-key: fixture",
                vec![
                    json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"hidden"},part]},"finishReason":"STOP"}],"usageMetadata":{"totalTokenCount":12}}),
                ],
            )
        }
        _ => {
            let delta = if action {
                json!({"tool_calls":[{"index":0,"function":{"name":"server","arguments":args.to_string()}}]})
            } else {
                json!({"content":text})
            };
            let finish = if action { "tool_calls" } else { "stop" };
            (
                "chat/completions",
                "authorization: bearer fixture",
                vec![
                    json!({"choices":[{"delta":delta}]}),
                    json!({"choices":[{"finish_reason":finish}],"usage":{"total_tokens":12}}),
                ],
            )
        }
    };
    let respond = async {
        let (socket, _) = listener.accept().await?;
        let mut reader = BufReader::new(socket);
        let mut line = String::new();
        reader.read_line(&mut line).await?;
        assert_eq!(line, format!("POST /v1/{path} HTTP/1.1\r\n"));
        let mut length = 0;
        let mut auth = false;
        loop {
            line.clear();
            assert!(reader.read_line(&mut line).await? > 0);
            if line == "\r\n" {
                break;
            }
            let key = line.trim().to_ascii_lowercase();
            auth |= key == header;
            if let Some(size) = key.strip_prefix("content-length: ") {
                length = size.parse::<usize>()?;
            }
        }
        assert!(auth && (1..=65536).contains(&length));
        let mut body = vec![0; length];
        reader.read_exact(&mut body).await?;
        let request: Value = serde_json::from_slice(&body)?;
        assert_eq!(request.get("tools").is_some(), action);
        let mut socket = reader.into_inner();
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
            )
            .await?;
        for event in events {
            let line = format!("data: {event}\r\n\r\n");
            for chunk in line.as_bytes().chunks(7) {
                socket.write_all(chunk).await?;
            }
        }
        socket.shutdown().await?;
        Ok::<_, anyhow::Error>(())
    };
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let history = [Turn {
        role: "user".into(),
        text: "status".into(),
        ..Default::default()
    }];
    let tools = Tools::for_mode(if action { Mode::ReadOnly } else { Mode::Chat });
    let ((), reply) = tokio::try_join!(respond, cfg.stream_with_tools(&history, tools, tx))?;
    assert_eq!(reply.tokens, 12);
    if action {
        assert_eq!(reply.action.unwrap().operation, "metrics");
    } else {
        assert!(reply.action.is_none());
        assert_eq!(rx.recv().await.as_deref(), Some(text));
    }
    assert!(rx.recv().await.is_none());
    Ok(())
}

#[tokio::test]
async fn provider_chat_and_read_only_streams() -> Result<()> {
    for provider in PROVIDERS.iter() {
        for action in [false, true] {
            tokio::time::timeout(
                std::time::Duration::from_secs(8),
                exchange(provider.name, action),
            )
            .await??;
        }
    }
    Ok(())
}
