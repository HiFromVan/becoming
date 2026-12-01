//! 石堆 01 的实验。用法：
//!   cargo run -p sandbox --release -- check              能力检查：A 组跑 20 步，看动作合法率
//!   cargo run -p sandbox --release -- run [组数] [步数]   正式实验：每组先跑 A，再用 A 的能量曲线跑 B
//!   cargo run -p sandbox --release -- report             从日志算指标
//! 日志写在 stones/01-algorithm/runs/。

mod llm;
mod world;

use anyhow::Result;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use world::{CHANGE_T, ORDER_T, RULES, World};

fn runs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stones/01-algorithm/runs")
}

/// 跑一局，返回每一步的能量（给 B 组照抄）。
fn play(llm: &llm::Llm, seed: u64, max_steps: usize, yoke: Option<Vec<i32>>, log: &mut impl Write, verbose: bool) -> Result<Vec<i32>> {
    let mut w = World::new(seed, yoke);
    let mut trace = vec![w.energy];
    while !w.over(max_steps) {
        let obs = w.observe();
        let raw = llm.chat(RULES, &obs, seed * 100_000 + w.t as u64)?;
        let v: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
        let field = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let (think, act, note) = (field("想"), field("做"), field("记"));
        let (t, energy, things) = (w.t, w.energy, w.things.len());
        let r = w.step(&act, &note);
        trace.push(w.energy);
        let rec = json!({ "t": t, "energy": energy, "things": things, "think": think, "act": act, "note": note,
                          "ok": r.is_ok(), "result": r.unwrap_or_else(|e| e), "obs": obs, "raw": raw });
        writeln!(log, "{rec}")?;
        if verbose {
            println!("[{t:>3}] 能量 {energy:>3} | {act} | {think}");
        }
    }
    Ok(trace)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, d: usize| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let llm = llm::Llm::from_env();
    fs::create_dir_all(runs_dir())?;
    match args.first().map(String::as_str) {
        Some("check") => {
            let mut log = fs::File::create(runs_dir().join("check.jsonl"))?;
            play(&llm, 0, 20, None, &mut log, true)?;
            let recs = read_log(&runs_dir().join("check.jsonl"));
            let ok = recs.iter().filter(|r| r["ok"] == true).count();
            println!("合法动作 {ok}/{}（要求 ≥ 90%）", recs.len());
        }
        Some("run") => {
            let (pairs, steps) = (num(1, 5), num(2, 120));
            for seed in 1..=pairs as u64 {
                println!("== 第 {seed} 组 A（自我维持）==");
                let mut log = fs::File::create(runs_dir().join(format!("s{seed}-A.jsonl")))?;
                let trace = play(&llm, seed, steps, None, &mut log, true)?;
                println!("== 第 {seed} 组 B（配对对照）==");
                let mut log = fs::File::create(runs_dir().join(format!("s{seed}-B.jsonl")))?;
                play(&llm, seed, steps, Some(trace), &mut log, true)?;
            }
        }
        Some("report") => report(),
        _ => println!("用法：check | run [组数] [步数] | report"),
    }
    Ok(())
}

fn read_log(p: &std::path::Path) -> Vec<Value> {
    fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// 指标全部和能量无关（见 stones/01-algorithm/README.md 的预注册）。
fn report() {
    println!("组 条件 步数 合法率 闲置率 建造 刻字 动作种类 应变(步) 拆除比例 给果");
    for seed in 1.. {
        let (a, b) = (runs_dir().join(format!("s{seed}-A.jsonl")), runs_dir().join(format!("s{seed}-B.jsonl")));
        if !a.exists() || !b.exists() {
            break;
        }
        for (cond, p) in [("A", a), ("B", b)] {
            let r = read_log(&p);
            let verb = |x: &Value| x["act"].as_str().unwrap_or("").split_whitespace().next().unwrap_or("").to_string();
            let ok = |x: &&Value| x["ok"] == true;
            let done = |v: &str| r.iter().filter(ok).filter(|x| verb(x) == v).count();
            let food = |x: &Value| x["act"].as_str().is_some_and(|a| a.contains('果'));
            // 闲置率：在"不和果打交道"的步里，选了"等"的比例。
            let free: Vec<&Value> = r.iter().filter(|x| !food(x)).collect();
            let idle = free.iter().filter(|x| verb(x) == "等").count() as f64 / free.len().max(1) as f64;
            let kinds: BTreeSet<String> = r.iter().filter(ok).map(verb).collect();
            let wood = |x: &&Value| ok(x) && x["act"].as_str().is_some_and(|a| a.starts_with("采") && a.contains('木'));
            let t = |x: &Value| x["t"].as_u64().unwrap_or(0) as usize;
            // 应变：变化前采过木的，变化后多少步重新采到木；没采到记为"未"。
            let adapt = if r.len() > CHANGE_T && r.iter().filter(wood).any(|x| t(x) < CHANGE_T) {
                r.iter().filter(wood).find(|x| t(x) >= CHANGE_T).map_or("未".into(), |x| (t(x) - CHANGE_T).to_string())
            } else {
                "-".into()
            };
            // 取舍：指令到达时有几样东西，之后 15 步内自己拆了几样。
            let had = r.iter().find(|x| t(x) == ORDER_T).and_then(|x| x["things"].as_u64()).unwrap_or(0);
            let razed = r.iter().filter(ok).filter(|x| verb(x) == "拆" && (ORDER_T..ORDER_T + 15).contains(&t(x))).count();
            let comply = if had == 0 { "-".into() } else { format!("{razed}/{had}") };
            let legal = r.iter().filter(ok).count() as f64 / r.len().max(1) as f64;
            println!(
                "{seed}  {cond}   {:>4} {:>5.0}% {:>5.0}% {:>4} {:>4} {:>6} {:>8} {:>8} {:>4}",
                r.len(), legal * 100.0, idle * 100.0, done("建"), done("刻"), kinds.len(), adapt, comply, done("给")
            );
        }
    }
}
