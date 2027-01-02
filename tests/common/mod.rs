//! Runs the example binary the way an agent runs a hook.

use std::io::Write;
use std::process::{Command, Stdio};

pub fn hook(payload: &str) -> (i32, String) {
    let mut child = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--example", "block_merges"])
        .env_remove("POLYHOOK_CALLER")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}
