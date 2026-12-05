//! 石堆 04：分清我和世界。
//!
//! 世界和小车沿用石堆 03（对称 Braitenberg 小车 3 个参数；3 块食物；不会死；R′ 式学习：
//! 平均奖励为负时在当前参数附近随机跳一步）。新增"本体感觉"：每一步感到自己实际转了多少、前进了多少。
//!
//! 三组只差对自己身体的模型：
//!   R  不建模：动作直接发给轮子。
//!   S  分清我和世界：实际运动 = A × 轮子指令 + [c, 0]。A 是"我"，c（不管指令如何都存在的转向）是"世界"。
//!      先把想要的运动减去 c，再用 A 的逆换算成轮子指令。
//!   S0 不分：实际运动 = A × 轮子指令。所有偏差都算在"我"头上。
//!
//!   cargo run -p selfworld --release            正式实验（种子 3001–3100）
//!   cargo run -p selfworld --release -- check   设计自检（种子 101–120）
//!   cargo run -p selfworld --release -- calib   定水流强度：冻结的好小车在不同水流下 5000 步吃多少

use selfworld::*;

fn param(name: &str, default: f64) -> f64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn main() {
    let current = param("CURRENT", 0.1); // 按预注册规则校准得到
    match std::env::args().nth(1).as_deref() {
        Some("calib") => {
            for w in [0.0, 0.02, 0.05, 0.1, 0.2] {
                let mut eats = vec![];
                for seed in 1..=10 {
                    let mut c = Car::new(Kind::R, seed);
                    c.q = [0.0, 2.0, 0.3];
                    c.current = w;
                    for _ in 0..5000 {
                        // 只走不学：冻结参数
                        let q = c.q;
                        c.step();
                        c.q = q;
                    }
                    eats.push(c.eaten);
                }
                println!("水流 {w}：{eats:?}（5000 步约需 {:.0} 块）", 5000.0 * DECAY / FOOD_E);
            }
        }
        Some("check") => {
            // 自检 1：初始学会率；没有扰动时模型保持正常。
            let mut learned = [0; 3];
            for seed in 101..=120 {
                let (out, cars) = run_seed(seed, current);
                for g in 0..3 {
                    learned[g] += out[g][0].is_some() as usize;
                }
                if seed <= 103 {
                    println!("种子 {seed} 学会后  S: {}   S0: {}", fmt_model(&cars[1]), fmt_model(&cars[2]));
                }
            }
            println!("初始学会（20 个种子）：R {}  S {}  S0 {}", learned[0], learned[1], learned[2]);
            // 自检 2、3：扰动后 2000 步，身体模型变成什么样。
            for k in 0..3 {
                for kind in [Kind::S, Kind::S0] {
                    let mut c = Car::new(kind, 101);
                    c.q = [0.0, 2.0, 0.3];
                    c.perturb(k, current);
                    let n = param("CHECK_STEPS", 2000.0) as usize;
                    for _ in 0..n {
                        c.step();
                    }
                    println!("{} 后 {n} 步  {kind:?}: {}", PERTURB[k], fmt_model(&c));
                }
            }
            println!("（正常身体 A=[[-0.30 +0.30] [+0.50 +0.50]]；左右轮对调后应为 [[+0.30 -0.30] [+0.50 +0.50]]；右轮反转后应为 [[-0.30 -0.30] [+0.50 -0.50]]；水流 {current} 下 S 的 c 应接近 {current}）");
        }
        _ => {
            let seeds: Vec<u64> = (3001..=3100).collect();
            let all: Vec<_> = seeds.iter().map(|&s| run_seed(s, current).0).collect();
            let fail = CAP + 1;
            let col = |g: usize, k: usize| -> Vec<usize> { all.iter().map(|r| r[g][k].unwrap_or(fail)).collect() };
            let ok = |g: usize, k: usize| all.iter().filter(|r| r[g][k].is_some()).count();
            let med = |v: Vec<usize>| {
                let mut v = v;
                v.sort();
                let m = v[v.len() / 2];
                if m > CAP { "未恢复".to_string() } else { m.to_string() }
            };
            println!("{} 个种子，水流 {current}。成功数（中位步数）", seeds.len());
            println!("{:<12} {:>16} {:>16} {:>16}", "", "R′ 不建模", "S 分清", "S0 不分");
            for k in 0..5 {
                let name = if k == 0 { "初始学会" } else { PERTURB[k - 1] };
                print!("{name:<12}");
                for g in 0..3 {
                    print!(" {:>8}（{:>6}）", ok(g, k), med(col(g, k)));
                }
                println!();
            }
            println!("\n扰动          S 快于 R′ 的 p   S 快于 S0 的 p   R′ 快于 S 的 p");
            let mut p = [[0.0; 3]; 4];
            for k in 0..4 {
                let (r, s, s0) = (col(0, k + 1), col(1, k + 1), col(2, k + 1));
                p[k] = [perm_test(&s, &r), perm_test(&s, &s0), perm_test(&r, &s)];
                println!("{:<12} {:>12.4} {:>14.4} {:>14.4}", PERTURB[k], p[k][0], p[k][1], p[k][2]);
            }
            let a = p[0][0] < 0.05 && p[1][0] < 0.05;
            let b = p[2][1] < 0.05;
            let c = p[3][2] >= 0.05;
            println!("\n(a) 自我模型有用（两种'我变了'上 S 都快于 R′）：{a}");
            println!("(b) 分清有用（水流上 S 快于 S0）：{b}");
            println!("(c) 不添乱（食物集中上 R′ 不快于 S）：{c}");
            println!("论断：{}", if a && b && c { "站住" } else { "被推翻" });
        }
    }
}
