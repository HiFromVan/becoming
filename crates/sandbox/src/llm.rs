//! 本机 Ollama 的最小客户端：一次请求一个回答，不依赖 HTTP 库。

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;

pub struct Llm {
    pub host: String,
    pub model: String,
}

impl Llm {
    pub fn from_env() -> Self {
        let get = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        Llm { host: get("OLLAMA_HOST_ADDR", "127.0.0.1:11434"), model: get("BECOMING_MODEL", "qwen3.6:35b-a3b") }
    }

    /// 固定种子、要求 JSON 输出、关闭"思考"模式（快，也让两组条件一致）。
    pub fn chat(&self, system: &str, user: &str, seed: u64) -> Result<String> {
        let body = json!({
            "model": self.model, "stream": false, "think": false, "format": "json",
            "options": { "seed": seed, "temperature": 0.7, "num_ctx": 8192 },
            "messages": [{ "role": "system", "content": system }, { "role": "user", "content": user }],
        })
        .to_string();
        let mut s = TcpStream::connect(&self.host).with_context(|| format!("连不上 Ollama（{}），先运行 ollama serve", self.host))?;
        write!(s, "POST /api/chat HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", self.host, body.len())?;
        s.write_all(body.as_bytes())?;
        let mut raw = Vec::new();
        s.read_to_end(&mut raw)?;

        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(|| anyhow!("HTTP 响应不完整"))?;
        let head = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
        let mut body = raw[split + 4..].to_vec();
        if head.contains("transfer-encoding: chunked") {
            body = dechunk(&body);
        }
        let v: Value = serde_json::from_slice(&body).context("Ollama 返回的不是 JSON")?;
        if let Some(e) = v.get("error") {
            bail!("Ollama 报错：{e}");
        }
        Ok(v["message"]["content"].as_str().unwrap_or_default().to_string())
    }
}

fn dechunk(mut b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(i) = b.windows(2).position(|w| w == b"\r\n") {
        let n = usize::from_str_radix(String::from_utf8_lossy(&b[..i]).trim(), 16).unwrap_or(0);
        if n == 0 || b.len() < i + 2 + n {
            break;
        }
        out.extend_from_slice(&b[i + 2..i + 2 + n]);
        b = &b[(i + 4 + n).min(b.len())..];
    }
    out
}
