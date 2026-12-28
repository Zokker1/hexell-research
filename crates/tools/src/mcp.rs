use hexel_policy::Result;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// Compute canonical SHA-256 fingerprint of an MCP tool's description and inputSchema.
/// Any change invalidates previous user approval and forces re-approval.
pub fn tool_schema_hash(tool: &Value) -> String {
    let canonical = json!({
        "name": tool["name"],
        "description": tool["description"],
        "inputSchema": tool["inputSchema"],
    })
    .to_string();
    format!("{:x}", Sha256::digest(canonical.as_bytes()))
}

#[derive(Clone, Debug)]
pub struct DiscoveredTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub schema_sha256: String,
    pub approval_state: &'static str, // "approved" | "unapproved" | "schema_changed"
}

impl DiscoveredTool {
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": self.input_schema,
            "schema_sha256": self.schema_sha256,
            "approval_state": self.approval_state,
        })
    }
}

pub struct StdioSession {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next_id: u64,
}

impl StdioSession {
    /// Spawn an explicitly approved local stdio MCP server with a scrubbed environment.
    /// Zero host secrets or API keys are inherited.
    pub fn spawn(program: &Path, args: &[&str]) -> Result<Self> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(sysroot) = std::env::var_os("SystemRoot") {
            cmd.env("SystemRoot", sysroot);
        }
        if let Some(windir) = std::env::var_os("windir") {
            cmd.env("windir", windir);
        }

        let mut child = cmd.spawn().map_err(|_| "mcp spawn failed")?;
        let stdin = child.stdin.take().ok_or("mcp stdin missing")?;
        let stdout = child.stdout.take().ok_or("mcp stdout missing")?;
        let (tx, rx) = mpsc::channel();

        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(l) = line else { break };
                if l.trim().is_empty() {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<Value>(&l) {
                    if tx.send(val).is_err() {
                        break;
                    }
                }
            }
        });

        Ok(Self {
            child,
            stdin,
            rx,
            next_id: 1,
        })
    }

    fn send_json(&mut self, msg: &Value) -> Result<()> {
        let mut line = serde_json::to_string(msg).map_err(|_| "mcp encode")?;
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .map_err(|_| "mcp write")?;
        self.stdin.flush().map_err(|_| "mcp flush")?;
        Ok(())
    }

    fn request(
        &mut self,
        method: &str,
        params: Value,
        cancel: &AtomicBool,
        timeout: Duration,
    ) -> Result<Value> {
        if cancel.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        let id = self.next_id;
        self.next_id += 1;
        self.send_json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }))?;

        let start = Instant::now();
        loop {
            if cancel.load(Ordering::Acquire) {
                let _ = self.send_json(&json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/cancelled",
                    "params": {"requestId": id, "reason": "user_cancelled"},
                }));
                return Err("cancelled");
            }
            if start.elapsed() >= timeout {
                let _ = self.send_json(&json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/cancelled",
                    "params": {"requestId": id, "reason": "timeout"},
                }));
                return Err("timeout");
            }
            match self.rx.recv_timeout(Duration::from_millis(25)) {
                Ok(msg) if msg["id"].as_u64() == Some(id) => {
                    if msg.get("error").is_some() {
                        return Err("mcp error");
                    }
                    return Ok(msg["result"].clone());
                }
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err("mcp disconnected"),
            }
        }
    }

    pub fn close(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for StdioSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Bounded MCP client: OFF by default, no auto-discovery, no auto-install.
/// Every server and every tool (bound to its exact schema SHA-256) requires explicit approval.
#[derive(Default)]
pub struct McpRegistry {
    allowed_servers: BTreeMap<String, String>, // server_id -> label
    approved_tools: BTreeMap<(String, String), String>, // (server_id, tool_name) -> schema_sha256
    sessions: BTreeMap<String, StdioSession>,
}

impl McpRegistry {
    pub fn allow_server(
        &mut self,
        server_id: &str,
        label: &str,
        program: &Path,
        args: &[&str],
        timeout: Duration,
    ) -> Result<()> {
        if server_id.trim().is_empty() || label.trim().is_empty() {
            return Err("invalid server");
        }
        let mut session = StdioSession::spawn(program, args)?;
        let cancel = AtomicBool::new(false);
        session.request(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "hexel-research", "version": "0.1.0"},
            }),
            &cancel,
            timeout,
        )?;
        self.allowed_servers
            .insert(server_id.to_string(), label.to_string());
        self.sessions.insert(server_id.to_string(), session);
        Ok(())
    }

    pub fn list_tools(&mut self, server_id: &str, timeout: Duration) -> Result<Vec<DiscoveredTool>> {
        if !self.allowed_servers.contains_key(server_id) {
            return Err("server not approved");
        }
        let session = self.sessions.get_mut(server_id).ok_or("server offline")?;
        let cancel = AtomicBool::new(false);
        let res = session.request("tools/list", json!({}), &cancel, timeout)?;
        let rows = res["tools"].as_array().ok_or("invalid tools list")?;
        let mut out = Vec::new();
        for t in rows {
            let name = t["name"].as_str().ok_or("invalid tool")?.to_string();
            let description = t["description"].as_str().unwrap_or("").to_string();
            let input_schema = t["inputSchema"].clone();
            let schema_sha256 = tool_schema_hash(t);
            let approval_state = match self.approved_tools.get(&(server_id.to_string(), name.clone())) {
                Some(h) if h == &schema_sha256 => "approved",
                Some(_) => "schema_changed",
                None => "unapproved",
            };
            out.push(DiscoveredTool {
                name,
                description,
                input_schema,
                schema_sha256,
                approval_state,
            });
        }
        Ok(out)
    }

    pub fn approve_tool(
        &mut self,
        server_id: &str,
        tool_name: &str,
        schema_sha256: &str,
    ) -> Result<()> {
        if !self.allowed_servers.contains_key(server_id) {
            return Err("server not approved");
        }
        if schema_sha256.len() != 64 || !schema_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid schema hash");
        }
        self.approved_tools.insert(
            (server_id.to_string(), tool_name.to_string()),
            schema_sha256.to_string(),
        );
        Ok(())
    }

    /// Call an approved MCP tool after re-verifying its live schema hash matches the user approval.
    pub fn call_tool(
        &mut self,
        server_id: &str,
        tool_name: &str,
        arguments: Value,
        cancel: &AtomicBool,
        timeout: Duration,
    ) -> Result<Value> {
        if !self.allowed_servers.contains_key(server_id) {
            return Err("server not approved");
        }
        let approved_hash = self
            .approved_tools
            .get(&(server_id.to_string(), tool_name.to_string()))
            .cloned()
            .ok_or("tool not approved")?;

        // Re-check live schema before calling: any schema change forces re-approval.
        let tools = self.list_tools(server_id, timeout)?;
        let live = tools
            .iter()
            .find(|t| t.name == tool_name)
            .ok_or("tool missing")?;
        if live.schema_sha256 != approved_hash {
            return Err("reapproval required");
        }

        let session = self.sessions.get_mut(server_id).ok_or("server offline")?;
        let raw = session.request(
            "tools/call",
            json!({"name": tool_name, "arguments": arguments}),
            cancel,
            timeout,
        )?;
        Ok(json!({
            "server": server_id,
            "tool": tool_name,
            "schema_sha256": approved_hash,
            "result": raw,
            "trust": "untrusted",
        }))
    }
}

/// Capability entries for the desktop UI (both default OFF until explicitly enabled by user).
pub fn extension_capabilities() -> Vec<Value> {
    vec![
        json!({
            "id": "browser.playwright",
            "label": "Eristetty Playwright-selain",
            "status": "installed",
            "default_enabled": false,
            "reason": "Käytetään vain kun tavallinen web-lukija ei riitä. Hävitettävä profiili, ei latauksia eikä evästeitä; alipyynnöt ja uudelleenohjaukset rajataan sallittuihin osoitteisiin.",
            "limitations": "Ei automaattista kirjautumista, lomakkeen lähettämistä tai julkaisua.",
        }),
        json!({
            "id": "mcp.client",
            "label": "MCP-asiakas (stdio)",
            "status": "installed",
            "default_enabled": false,
            "reason": "Oletuksena pois päältä. Palvelimet ja työkalut vaativat käyttäjän erillisen hyväksynnän; skeemamuutos vaatii uuden hyväksynnän.",
            "limitations": "Ei automaattista paketinhakua tai palvelinten etsintää.",
        }),
    ]
}
