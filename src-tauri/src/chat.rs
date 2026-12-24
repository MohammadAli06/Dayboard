use dayboard_core::model::{ChatReply, ChatRequest, Provider};
use std::{process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command};

fn decode(provider: Provider, raw: &str) -> Result<ChatReply, String> {
    let mut body = String::new();
    if provider == Provider::Opencode {
        for line in raw.lines() {
            if let Ok(event) = serde_json::from_str::<serde_json::Value>(line) {
                if event["type"] == "text" {
                    body.push_str(event["part"]["text"].as_str().unwrap_or_default());
                }
            }
        }
    } else {
        body.push_str(raw);
    }
    let json = body
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    serde_json::from_str(json).map_err(|_| {
        "Could not read a plan. Check your CLI login and model, then try again.".into()
    })
}

#[tauri::command]
pub async fn ask_provider(
    state: tauri::State<'_, super::State>,
    request: ChatRequest,
) -> Result<ChatReply, String> {
    let settings = state
        .core
        .lock()
        .await
        .settings()
        .map_err(|e| e.to_string())?;
    let provider = request.provider;
    if !settings.providers.contains(&provider) {
        return Err("Enable this provider in Preferences first.".into());
    }
    if request.conversation.len() > 24000 {
        return Err("Conversation too long. Start a new chat or shorten your message.".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let prompt = format!(
        r#"You are Dayboard's planning assistant. Never use tools, access files, or perform actions. Return only a JSON object matching this example:
{{"message":"Review this proposal.","draft":{{"projects":[{{"name":"Launch","kind":"coding","tasks":["Test app tomorrow 30m"]}}],"tasks":["Read today p2"]}}}}
Use null for draft when discussing or asking questions. Arrays can be empty. Only propose NEW projects (kind coding, college or personal) and tasks, at most 100 total. Use quick-add strings with optional today, tomorrow, p1-p4, estimates like 30m and hashtags. Do not claim changes were saved. Follow-ups revise the entire unsaved draft. Conversation in chronological order:
{}"#,
        request.conversation
    );
    let name = match provider {
        Provider::Codex => "codex",
        Provider::Opencode => "opencode",
        Provider::Agy => "agy",
    };
    let mut cmd = Command::new(name);
    #[cfg(windows)]
    {
        // npm and pnpm install command shims. Only constant arguments reach cmd.exe.
        if provider != Provider::Agy {
            cmd = Command::new("cmd.exe");
            cmd.args(["/d", "/c", name]);
        }
        cmd.creation_flags(0x08000000);
    }
    match provider {
        Provider::Codex => {
            cmd.args([
                "exec",
                "--ephemeral",
                "--ignore-user-config",
                "--skip-git-repo-check",
                "--sandbox",
                "read-only",
                "-",
            ]);
        }
        Provider::Opencode => {
            cmd.args(["run", "--agent", "plan", "--format", "json"])
                .env("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"*":"deny"}}"#);
        }
        Provider::Agy => {
            cmd.args([
                "--mode",
                "plan",
                "--sandbox",
                "--disable-slash-commands",
                "--print",
                &prompt,
            ]);
        }
    }
    cmd.current_dir(dir.path())
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|_| format!("Cannot start {name}. Install it on PATH and restart Dayboard."))?;
    let output = tokio::time::timeout(Duration::from_secs(120), async {
        if let Some(mut stdin) = child.stdin.take() {
            if provider != Provider::Agy {
                stdin.write_all(prompt.as_bytes()).await?;
            }
        }
        child.wait_with_output().await
    })
    .await
    .map_err(|_| "Provider timed out. Check your CLI and retry.")?
    .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "{name} failed. Check installation, login and default model in your terminal."
        ));
    }
    decode(provider, &String::from_utf8_lossy(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_chat_contract() {
        let reply = r#"{"message":"ok","draft":null}"#;
        let event = serde_json::json!({"type":"text","part":{"text":reply}});
        assert_eq!(
            decode(Provider::Opencode, &event.to_string())
                .unwrap()
                .message,
            "ok"
        );
        assert!(decode(
            Provider::Codex,
            r#"{"message":"x","draft":{"command":"delete_task"}}"#
        )
        .is_err());
        assert!(decode(Provider::Agy, reply).is_ok());
    }
}
