//! Running the game: prepare → spawn → stream logs → report exit.

use crate::state::{AppState, Running, LOG_CAP};
use doza_core::crash::{self, Diagnosis};
use doza_core::download::{Progress, ProgressFn};
use doza_core::install::GlobalLaunch;
use doza_core::instance::{now, Instance};
use doza_core::logparse::{LogLine, LogParser};
use doza_core::{launch, Error, Result};
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub instance_id: String,
    #[serde(flatten)]
    pub progress: Progress,
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StateEvent {
    pub instance_id: String,
    /// preparing | running | exited | crashed | error
    pub state: String,
    pub code: Option<i32>,
    pub message: Option<String>,
    pub diagnosis: Vec<Diagnosis>,
    pub playtime_secs: Option<u64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LogEvent {
    instance_id: String,
    lines: Vec<LogLine>,
}

fn emit_state(app: &AppHandle, e: StateEvent) {
    let _ = app.emit("game-state", e);
}

pub fn progress_fn(app: &AppHandle, id: &str) -> ProgressFn {
    let app = app.clone();
    let id = id.to_string();
    Arc::new(move |p: Progress| {
        let _ = app.emit(
            "progress",
            ProgressEvent {
                instance_id: id.clone(),
                progress: p,
            },
        );
    })
}

struct BusyGuard {
    app: AppHandle,
    id: String,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.app
            .state::<AppState>()
            .busy
            .lock()
            .unwrap()
            .remove(&self.id);
    }
}

/// Kicks off a launch in the background. Progress, logs and the outcome
/// arrive as events.
pub fn start(app: AppHandle, id: String, server: Option<String>) -> Result<()> {
    let state = app.state::<AppState>();
    if state.running.lock().unwrap().contains_key(&id) {
        return Err(Error::other("already running"));
    }
    if !state.busy.lock().unwrap().insert(id.clone()) {
        return Err(Error::other("already starting"));
    }
    let session = state.accounts.selected().ok_or_else(|| {
        state.busy.lock().unwrap().remove(&id);
        Error::Auth("Sign in with ely.by first.".into())
    })?;

    tauri::async_runtime::spawn(async move {
        let guard = BusyGuard {
            app: app.clone(),
            id: id.clone(),
        };
        emit_state(
            &app,
            StateEvent {
                instance_id: id.clone(),
                state: "preparing".into(),
                ..Default::default()
            },
        );
        if let Err(e) = run(&app, &id, session, server, guard).await {
            emit_state(
                &app,
                StateEvent {
                    instance_id: id.clone(),
                    state: "error".into(),
                    message: Some(e.to_string()),
                    ..Default::default()
                },
            );
        }
    });
    Ok(())
}

async fn run(
    app: &AppHandle,
    id: &str,
    session: doza_core::auth::Session,
    server: Option<String>,
    guard: BusyGuard,
) -> Result<()> {
    let state = app.state::<AppState>();
    let core = state.core.clone();
    let settings = state.settings();
    let mut inst = Instance::load(&core.paths, id)?;
    let g = GlobalLaunch {
        memory_mb: settings.memory_mb,
        optimized_flags: settings.optimized_flags,
        jvm_args: settings.jvm_args.clone(),
        java_path: settings.java_path.clone(),
        server,
    };
    let progress = progress_fn(app, id);
    let prepared = core
        .prepare_launch(&mut inst, &session, &g, &progress)
        .await?;
    if prepared.session.access_token != session.access_token {
        let _ = state.accounts.save(&prepared.session);
    }

    let mut child = launch::spawn(&prepared.plan, prepared.java_major)?;
    let started = Instant::now();
    let (kill_tx, mut kill_rx) = tokio::sync::oneshot::channel();
    state.running.lock().unwrap().insert(
        id.to_string(),
        Running {
            kill: Some(kill_tx),
        },
    );
    drop(guard);
    state
        .logs
        .lock()
        .unwrap()
        .insert(id.to_string(), Default::default());

    inst.last_played = Some(now());
    let _ = inst.save(&core.paths);
    let mut s = state.settings();
    s.last_instance = Some(id.to_string());
    let _ = state.save_settings(s);

    emit_state(
        app,
        StateEvent {
            instance_id: id.into(),
            state: "running".into(),
            ..Default::default()
        },
    );
    let hide = settings.hide_on_launch;
    if hide {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
    }

    let header = format!(
        "{} {}",
        prepared.plan.java.display(),
        launch::redact(&prepared.plan.args, &prepared.session.access_token).join(" ")
    );
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let _ = tx.send(format!("[doza] {header}"));
    for pipe in [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(pipe);
            let mut buf = Vec::new();
            while let Ok(n) = reader.read_until(b'\n', &mut buf).await {
                if n == 0 {
                    break;
                }
                let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
                buf.clear();
            }
        });
    }
    drop(tx);

    // Batch log lines so the UI gets at most ~10 updates a second.
    let token = prepared.session.access_token.clone();
    let log_app = app.clone();
    let log_id = id.to_string();
    let pump = tokio::spawn(async move {
        let mut parser = LogParser::new();
        let mut batch: Vec<LogLine> = Vec::new();
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        loop {
            tokio::select! {
                line = rx.recv() => match line {
                    Some(l) => {
                        let l = if token.is_empty() { l } else { l.replace(&token, "••••••") };
                        batch.extend(parser.push(&l));
                    }
                    None => break,
                },
                _ = tick.tick() => flush(&log_app, &log_id, &mut batch),
            }
        }
        flush(&log_app, &log_id, &mut batch);
    });

    let status = tokio::select! {
        s = child.wait() => s,
        _ = &mut kill_rx => {
            let _ = child.kill().await;
            child.wait().await
        }
    };
    let _ = pump.await;

    state.running.lock().unwrap().remove(id);
    let played = started.elapsed().as_secs();
    if let Ok(mut fresh) = Instance::load(&core.paths, id) {
        fresh.playtime_secs += played;
        fresh.last_played = Some(now());
        let _ = fresh.save(&core.paths);
    }
    if hide {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }

    let code = status.ok().and_then(|s| s.code());
    let crashed = code.is_some_and(|c| c != 0) && played > 0;
    let diagnosis = if crashed {
        let text = state
            .logs
            .lock()
            .unwrap()
            .get(id)
            .map(|q| {
                q.iter()
                    .map(|l| l.message.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        let mut d = crash::analyze(&text);
        // The game's own crash report often has the real cause.
        let reports = inst.game_dir(&core.paths).join("crash-reports");
        if let Some(newest) = std::fs::read_dir(&reports)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                e.metadata()
                    .and_then(|m| m.modified())
                    .is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() <= played + 5))
            })
            .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        {
            if let Ok(report) = std::fs::read_to_string(newest.path()) {
                for x in crash::analyze(&report) {
                    if !d.contains(&x) {
                        d.push(x);
                    }
                }
            }
        }
        d
    } else {
        vec![]
    };
    emit_state(
        app,
        StateEvent {
            instance_id: id.into(),
            state: if crashed { "crashed" } else { "exited" }.into(),
            code,
            diagnosis,
            playtime_secs: Some(played),
            ..Default::default()
        },
    );
    Ok(())
}

fn flush(app: &AppHandle, id: &str, batch: &mut Vec<LogLine>) {
    if batch.is_empty() {
        return;
    }
    let lines = std::mem::take(batch);
    {
        let state = app.state::<AppState>();
        let mut logs = state.logs.lock().unwrap();
        let q = logs.entry(id.to_string()).or_default();
        for l in &lines {
            if q.len() >= LOG_CAP {
                q.pop_front();
            }
            q.push_back(l.clone());
        }
    }
    let _ = app.emit(
        "game-log",
        LogEvent {
            instance_id: id.to_string(),
            lines,
        },
    );
}

pub fn kill(app: &AppHandle, id: &str) -> bool {
    let state = app.state::<AppState>();
    let mut running = state.running.lock().unwrap();
    match running.get_mut(id).and_then(|r| r.kill.take()) {
        Some(tx) => tx.send(()).is_ok(),
        None => false,
    }
}
