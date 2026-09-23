//! Turns game output (plain lines or log4j XML events) into structured lines.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub level: String,
    pub thread: Option<String>,
    pub time: Option<u64>,
    pub message: String,
}

#[derive(Default)]
pub struct LogParser {
    in_event: bool,
    level: String,
    thread: Option<String>,
    time: Option<u64>,
    capture: Option<String>,
    message: String,
}

fn attr(line: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let start = line.find(&key)? + key.len();
    let end = line[start..].find('"')? + start;
    Some(
        line[start..end]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&"),
    )
}

fn plain_level(line: &str) -> &'static str {
    for lvl in ["FATAL", "ERROR", "WARN", "DEBUG", "TRACE"] {
        if line.contains(&format!("/{lvl}]")) || line.contains(&format!("[{lvl}]")) {
            return match lvl {
                "FATAL" => "ERROR",
                "ERROR" => "ERROR",
                "WARN" => "WARN",
                "DEBUG" => "DEBUG",
                _ => "TRACE",
            };
        }
    }
    if line.starts_with("\tat ") || line.starts_with("Caused by:") || line.contains("Exception") {
        return "ERROR";
    }
    "INFO"
}

impl LogParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds one raw line; returns zero or more finished log lines.
    pub fn push(&mut self, raw: &str) -> Vec<LogLine> {
        let line = raw.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim_start();

        if !self.in_event {
            if trimmed.starts_with("<log4j:Event") {
                self.in_event = true;
                self.level = attr(trimmed, "level").unwrap_or_else(|| "INFO".into());
                self.thread = attr(trimmed, "thread");
                self.time = attr(trimmed, "timestamp").and_then(|t| t.parse().ok());
                self.message.clear();
                self.capture = None;
                return vec![];
            }
            if line.is_empty() {
                return vec![];
            }
            return vec![LogLine {
                level: plain_level(line).into(),
                thread: None,
                time: None,
                message: line.to_string(),
            }];
        }

        let mut rest = line;
        loop {
            if let Some(buf) = &mut self.capture {
                if let Some(end) = rest.find("]]>") {
                    buf.push_str(&rest[..end]);
                    let text = self.capture.take().unwrap();
                    if !self.message.is_empty() && !text.is_empty() {
                        self.message.push('\n');
                    }
                    self.message.push_str(text.trim_end());
                    rest = &rest[end + 3..];
                    continue;
                }
                buf.push_str(rest);
                buf.push('\n');
                return vec![];
            }
            if let Some(start) = rest.find("<![CDATA[") {
                self.capture = Some(String::new());
                rest = &rest[start + 9..];
                continue;
            }
            if rest.contains("</log4j:Event>") {
                self.in_event = false;
                return vec![LogLine {
                    level: std::mem::take(&mut self.level),
                    thread: self.thread.take(),
                    time: self.time.take(),
                    message: std::mem::take(&mut self.message),
                }];
            }
            return vec![];
        }
    }
}
