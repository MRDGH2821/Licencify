use std::fmt;
use std::io::IsTerminal;

/// Missing required input or other usage that the caller can fix with a flag.
#[derive(Debug)]
pub struct Usage {
    message: String,
}

impl fmt::Display for Usage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Usage {}

/// Compliance findings were already written to stdout.
#[derive(Debug)]
pub struct Compliance;

impl fmt::Display for Compliance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("compliance findings")
    }
}

impl std::error::Error for Compliance {}

pub fn usage(message: impl Into<String>) -> anyhow::Error {
    anyhow::Error::from(Usage {
        message: message.into(),
    })
}

pub fn compliance() -> anyhow::Error {
    anyhow::Error::from(Compliance)
}

pub fn no_input_from_env() -> bool {
    std::env::var("LICENCIFY_NO_INPUT")
        .ok()
        .is_some_and(|value| value.trim() == "1")
}

/// `0` success, `1` runtime, `2` usage, `75` transient upstream.
pub fn exit_code(err: &anyhow::Error) -> i32 {
    for cause in err.chain() {
        if cause.downcast_ref::<Usage>().is_some() {
            return 2;
        }
        if is_transient(cause) {
            return 75;
        }
    }
    1
}

fn is_transient(cause: &(dyn std::error::Error + 'static)) -> bool {
    if let Some(error) = cause.downcast_ref::<ureq::Error>() {
        return match error {
            ureq::Error::StatusCode(code) => matches!(*code, 408 | 429 | 500 | 502 | 503 | 504),
            ureq::Error::Timeout(_) | ureq::Error::ConnectionFailed | ureq::Error::HostNotFound => {
                true
            }
            ureq::Error::Io(io) => transient_io(io),
            _ => false,
        };
    }
    cause
        .downcast_ref::<std::io::Error>()
        .is_some_and(transient_io)
}

fn transient_io(io: &std::io::Error) -> bool {
    matches!(
        io.kind(),
        std::io::ErrorKind::TimedOut
            | std::io::ErrorKind::ConnectionRefused
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::ConnectionAborted
            | std::io::ErrorKind::HostUnreachable
            | std::io::ErrorKind::NetworkUnreachable
            | std::io::ErrorKind::UnexpectedEof
    )
}

/// `NO_COLOR` wins over a TTY and over `CLICOLOR_FORCE`.
pub fn color_enabled(is_tty: bool) -> bool {
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    if std::env::var_os("CLICOLOR_FORCE").is_some_and(|value| value != "0" && !value.is_empty()) {
        return true;
    }
    is_tty
}

pub fn paint_error(text: &str) -> String {
    if color_enabled(std::io::stderr().is_terminal()) {
        format!("\x1b[31m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}
