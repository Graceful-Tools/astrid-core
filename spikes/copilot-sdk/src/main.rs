//! ADEV-251 Copilot Local, Phase 0 spike (throwaway).
//!
//! 1. Starts the user's installed Copilot CLI as a child process over stdio
//!    (`RuntimeConnection::SpawnedStdio`), working in a scratch folder.
//! 2. Streams one answer.
//! 3. Defers a permission request (the handler returns `NoResult`, as a phone
//!    round trip would), then answers it after a delay, from outside the
//!    handler, by its request id (`session.permissions.handlePendingPermissionRequest`).
//!
//! Run: `cargo run -- [folder] [delay-seconds]`. `COPILOT_CLI_PATH` overrides `copilot` on PATH.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use copilot_sdk::handler::{PermissionHandler, PermissionResult};
use copilot_sdk::types::{CreateSessionOptions, MessageOptions, PermissionRequestData, RequestId, SessionId};
use copilot_sdk::{Client, ClientOptions, CliProgram, RuntimeConnection, SpawnedProcessOptions};
use tokio::sync::mpsc;

/// Records each request and leaves it pending, like posting a Decision comment and returning.
struct DeferToLater(mpsc::UnboundedSender<(RequestId, PermissionRequestData)>);

#[async_trait]
impl PermissionHandler for DeferToLater {
    async fn handle(&self, _session: SessionId, request_id: RequestId, data: PermissionRequestData) -> PermissionResult {
        let _ = self.0.send((request_id, data));
        PermissionResult::no_result()
    }
}

fn copilot_path() -> anyhow::Result<PathBuf> {
    if let Ok(path) = std::env::var("COPILOT_CLI_PATH") {
        return Ok(path.into());
    }
    let out = std::process::Command::new("which").arg("copilot").output()?;
    anyhow::ensure!(out.status.success(), "copilot is not on PATH; set COPILOT_CLI_PATH");
    Ok(String::from_utf8(out.stdout)?.trim().into())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let folder: PathBuf = std::env::args().nth(1).map(Into::into).unwrap_or_else(|| std::env::temp_dir().join("adev-251-spike"));
    let delay = Duration::from_secs(std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(5));
    std::fs::create_dir_all(&folder)?;
    let started = Instant::now();
    let t = move || format!("{:>6.1}s", started.elapsed().as_secs_f32());

    let mut process = SpawnedProcessOptions::new();
    process.program = CliProgram::Path(copilot_path()?);
    process.working_directory = folder.clone();
    let options = ClientOptions::new(copilot_sdk::ClientMode::CodingAgent)
        .with_runtime(RuntimeConnection::SpawnedStdio(process));
    let client = Client::start(options).await?;
    println!("[{}] runtime started as a child process in {}", t(), folder.display());

    let (tx, mut pending) = mpsc::unbounded_channel();
    let mut config = CreateSessionOptions::default()
        .with_permissions(|group| group.with_on_request(Arc::new(DeferToLater(tx))));
    config.events.streaming = Some(true);
    config.working_directory = Some(folder.clone());
    let session = Arc::new(client.create_session(config).await?);
    println!("[{}] session {}", t(), session.id());

    let mut events = session.subscribe();
    tokio::spawn(async move {
        while let Ok(event) = events.recv().await {
            match event.event_type.as_str() {
                "assistant.message_delta" => {
                    print!("{}", event.data.get("deltaContent").and_then(|c| c.as_str()).unwrap_or(""));
                    std::io::stdout().flush().ok();
                }
                "assistant.message" => println!(),
                "session.error" => eprintln!("\n[error] {}", event.data),
                other if other.starts_with("permission.") => println!("\n[event] {other}"),
                _ => {}
            }
        }
    });

    // The "phone": answers each pending request by id after `delay`.
    let answerer = session.clone();
    let approvals = tokio::spawn(async move {
        let mut answered = 0;
        while let Some((request_id, data)) = pending.recv().await {
            println!("\n[{}] permission request {request_id} ({:?}) is pending; answering in {delay:?}", t(), data.kind);
            tokio::time::sleep(delay).await;
            let applied = answerer
                .rpc()
                .permissions()
                .handle_pending_permission_request(copilot_sdk::rpc::PermissionDecisionRequest {
                    decision_context: None,
                    request_id: request_id.clone(),
                    result: copilot_sdk::rpc::PermissionDecision::ApproveOnce(Default::default()),
                })
                .await;
            println!("[{}] answered {request_id}: {applied:?}", t());
            answered += 1;
        }
        answered
    });

    let prompt = "Create a file named hello.txt in the current directory containing exactly: hi from the ADEV-251 spike. Then reply with one short sentence.";
    session.send_and_wait(MessageOptions::new(prompt).with_wait_timeout(Duration::from_secs(180))).await?;

    let wrote = std::fs::read_to_string(folder.join("hello.txt")).ok();
    println!("\n[{}] hello.txt: {wrote:?}", t());
    session.disconnect().await?;
    drop(session);
    println!("[{}] permission requests answered by id: {}", t(), approvals.await.unwrap_or(0));
    Ok(())
}
