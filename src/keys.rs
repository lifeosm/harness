//! API keys: the macOS login keychain, service `org.octolab.harness`.
//! `HARNESS_OPENAI_API_KEY` and `HARNESS_ANTHROPIC_API_KEY` override it.

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{Result, anyhow, bail};

pub const SERVICE: &str = "org.octolab.harness";
pub const PROVIDERS: [&str; 2] = ["openai", "anthropic"];

fn env_name(provider: &str) -> String {
    format!("HARNESS_{}_API_KEY", provider.to_uppercase())
}

pub fn get(provider: &str) -> Result<String> {
    if let Ok(k) = std::env::var(env_name(provider))
        && !k.trim().is_empty()
    {
        return Ok(k.trim().to_string());
    }
    let out = Command::new("security")
        .args(["find-generic-password", "-s", SERVICE, "-a", provider, "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || key.is_empty() {
        return Err(anyhow!(
            "no {provider} key: run `harness key set {provider}` or set {}",
            env_name(provider)
        ));
    }
    Ok(key)
}

pub fn source(provider: &str) -> Option<&'static str> {
    if std::env::var(env_name(provider)).is_ok_and(|k| !k.trim().is_empty()) {
        return Some("environment");
    }
    let ok = Command::new("security")
        .args(["find-generic-password", "-s", SERVICE, "-a", provider])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some("keychain")
}

/// Stores a key. It goes to `security` on stdin, never on the command line.
pub fn set(provider: &str, key: &str) -> Result<()> {
    if !PROVIDERS.contains(&provider) {
        bail!("provider must be openai or anthropic");
    }
    let key = key.trim();
    if key.is_empty() || key.chars().any(|c| c.is_whitespace() || c == '"' || c == '\\') {
        bail!("the key is empty or has spaces or quotes");
    }
    let mut child = Command::new("security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    {
        let stdin = child.stdin.as_mut().ok_or_else(|| anyhow!("security: no stdin"))?;
        writeln!(
            stdin,
            "add-generic-password -U -s {SERVICE} -a {provider} -l \"harness {provider}\" -w \"{key}\""
        )?;
    }
    let out = child.wait_with_output()?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() || err.contains("rror") {
        bail!("security: {}", err.trim());
    }
    Ok(())
}
