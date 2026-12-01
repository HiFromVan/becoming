//! 石堆 02：维持的必须是自己。
//!
//! Braitenberg 小车（两个传感器、两个轮子、6 个参数），三种学习方式：
//!   A 维持自己：能量低于阈值时参数随机漂移，能量正常时不动；没有奖励；能量归零就停止。
//!   B 配对对照：参数漂移逐步照抄 A，和自己的能量无关；不会停止。
//!   R 普通奖励学习：在线策略梯度，奖励 = 能量变化；能量归零只扣分。
//! 三组用同一个种子：同样的初始参数、同样的世界、同样的动作噪声序列。
//!
//! 每只小车先活到稳定（连续 stable() 步能量 ≥ 阈值），然后依次施加三种扰动，
//! 记录每次多少步后重新稳定：1 传感器左右对调；2 右轮力量减半；3 食物变少并集中到一块区域。
//!
//!   cargo run -p selfkeep --release            正式实验（20 个种子）
//!   cargo run -p selfkeep --release -- pilot   试跑 3 个种子，打印每个阶段
//!   cargo run -p selfkeep --release -- tune A|R  调参（只用种子 101–120，只看初始学会）
//!   cargo run -p selfkeep --release -- calib   校准世界：冻结参数小车 5000 步吃多少（INIT=6 个参数）

use std::f64::consts::PI;

const SIZE: f64 = 100.0; // 世界边长（上下左右相连）
fn food_n() -> usize { param("FOOD_N", 6.0) as usize }
const EAT_R: f64 = 4.0;
fn decay() -> f64 { param("DECAY", 0.0005) } // 每步消耗
const FOOD_E: f64 = 0.3; // 每块食物
const THETA: f64 = 0.5; // A 的阈值，也是"稳定"的标准
// 连续这么多步不低于阈值算稳定：取"从满能量饿到阈值"所需步数的 2 倍，不找食物的小车做不到。
fn stable() -> usize { (2.0 * THETA / decay()) as usize }
const CAP: usize = 20_000; // 每个阶段最多等这么多步
const NOISE: f64 = 0.1; // 轮子的动作噪声（三组相同）
const SPAN: f64 = 2.0; // A、B 重抽参数的范围 [-SPAN, SPAN]
const SEEDS: u64 = 20;

fn param(name: &str, default: f64) -> f64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64, stream: u64) -> Self {
        // 先把 (种子, 流) 充分打散，否则相邻种子的序列只差一位。
        let mut r = Rng(seed ^ stream.wrapping_mul(0xD1B5_4A32_D192_ED03));
        r.0 = r.next();
        r
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform().max(1e-12), self.uniform());
        (-2.0 * u.ln()).sqrt() * (2.0 * PI * v).cos()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    A,
    B,
    R,
}

struct World {
    food: Vec<(f64, f64)>,
    patch: Option<(f64, f64)>, // 扰动 3 之后：食物只在这块 40×40 区域里长
    rng: Rng,
}

impl World {
    fn spot(&mut self) -> (f64, f64) {
        match self.patch {
            None => (self.rng.uniform() * SIZE, self.rng.uniform() * SIZE),
            Some((px, py)) => ((px + self.rng.uniform() * 40.0) % SIZE, (py + self.rng.uniform() * 40.0) % SIZE),
        }
    }
}

/// 环面上从 a 指向 b 的最短位移。
fn delta(a: f64, b: f64) -> f64 {
    let d = b - a;
    d - SIZE * (d / SIZE).round()
}

/// 一生的记录：初始学会用了多少步，三次扰动各用了多少步恢复（None = 没恢复），死在第几步。
#[derive(Debug, Default)]
struct Life {
    learn: Option<usize>,
    recover: [Option<usize>; 3],
    died: Option<usize>,
}

/// 活一生。A 返回自己每一步的参数漂移（给 B 照抄）。
fn live(kind: Kind, seed: u64, yoke: &[bool], verbose: bool) -> (Life, Vec<bool>) {
    let (plast, alpha, lambda) = (param("PLAST", 0.03), param("ALPHA", 0.1), param("LAMBDA", 0.9));
    let mut init = Rng::new(seed, 1);
    let mut world = World { food: vec![], patch: None, rng: Rng::new(seed, 2) };
    world.food = (0..food_n()).map(|_| world.spot()).collect();
    let mut noise = Rng::new(seed, 3);
    let mut drift = Rng::new(seed, if kind == Kind::B { 5 } else { 4 });

    let mut p: [f64; 6] = std::array::from_fn(|_| init.uniform() * 2.0 - 1.0);
    if let Ok(v) = std::env::var("INIT").map(|v| v.trim().to_string()).and_then(|v| if v.is_empty() { Err(std::env::VarError::NotPresent) } else { Ok(v) }) {
        let v: Vec<f64> = v.split(',').filter_map(|x| x.parse().ok()).collect();
        p.copy_from_slice(&v[..6]);
    }
    let mut eaten = 0usize;
    // R 的探索噪声是它策略的一部分，允许单独调；A、B 用身体本身的噪声。
    let sigma = if kind == Kind::R { param("RNOISE", 0.3) } else { NOISE };
    let (fall, vmax, turn) = (param("FALL", 30.0), param("VMAX", 1.0), param("TURN", 0.3));
    let (mut x, mut y, mut h) = (init.uniform() * SIZE, init.uniform() * SIZE, init.uniform() * 2.0 * PI);
    let (mut swap, mut weak) = (false, false);
    let mut energy = 1.0;
    let (mut elig, mut rbar) = ([0.0; 6], 0.0); // R 的资格迹和平均奖励

    let mut life = Life::default();
    let mut jumps = vec![];
    let (mut phase, mut phase_start, mut calm) = (0usize, 0usize, 0usize);

    for t in 0.. {
        // 感知：两个传感器朝向左前、右前 45°，对每块食物按方向和距离加权。
        let mut s = [0.0f64; 2];
        for (i, side) in [1.0, -1.0].iter().enumerate() {
            let axis = h + side * PI / 4.0;
            for &(fx, fy) in &world.food {
                let (dx, dy) = (delta(x, fx), delta(y, fy));
                let d = (dx * dx + dy * dy).sqrt().max(1e-9);
                let cos = (dx * axis.cos() + dy * axis.sin()) / d;
                s[i] += cos.max(0.0) * (-d / fall).exp();
            }
        }
        if swap {
            s.swap(0, 1);
        }
        // 行动：m[0] 左轮，m[1] 右轮。
        let mut mu = [0.0; 2];
        let mut m = [0.0; 2];
        for i in 0..2 {
            mu[i] = (p[2 * i] * s[0] + p[2 * i + 1] * s[1] + p[4 + i]).tanh();
            m[i] = mu[i] + sigma * noise.normal();
        }
        let raw = m;
        let mut wheel = [m[0].clamp(-1.0, 1.0), m[1].clamp(-1.0, 1.0)];
        if weak {
            wheel[1] *= 0.5;
        }
        h += (wheel[1] - wheel[0]) * turn;
        let v = vmax * (wheel[0] + wheel[1]) / 2.0;
        x = (x + v * h.cos()).rem_euclid(SIZE);
        y = (y + v * h.sin()).rem_euclid(SIZE);

        // 能量
        let before = energy;
        energy -= decay();
        for k in 0..world.food.len() {
            let (fx, fy) = world.food[k];
            if delta(x, fx).hypot(delta(y, fy)) < EAT_R {
                energy += FOOD_E;
                eaten += 1;
                world.food[k] = world.spot();
            }
        }
        energy = energy.clamp(0.0, 1.0);

        // 学习
        match kind {
            Kind::A => {
                // Ashby 式超稳定：挨饿时以"饿的程度"成比例的概率，把整组参数重新随机抽一次。
                let jump = energy < THETA && drift.uniform() < plast * (THETA - energy) / THETA;
                jumps.push(jump);
                if jump {
                    p = std::array::from_fn(|_| (drift.uniform() * 2.0 - 1.0) * SPAN);
                }
            }
            Kind::B => {
                // 配对：重抽的时刻照抄 A，抽到的值来自 B 自己的随机数，和 B 的能量无关。
                if yoke.get(t).copied().unwrap_or(false) {
                    p = std::array::from_fn(|_| (drift.uniform() * 2.0 - 1.0) * SPAN);
                }
            }
            Kind::R => {
                let r = energy - before - if energy == 0.0 { 0.01 } else { 0.0 };
                rbar += 0.01 * (r - rbar);
                for i in 0..2 {
                    let g = (raw[i] - mu[i]) / (sigma * sigma) * (1.0 - mu[i] * mu[i]);
                    for (j, gj) in [(2 * i, g * s[0]), (2 * i + 1, g * s[1]), (4 + i, g)] {
                        elig[j] = lambda * elig[j] + gj;
                    }
                }
                (0..6).for_each(|j| p[j] = (p[j] + alpha * (r - rbar) * elig[j]).clamp(-5.0, 5.0));
            }
        }

        if kind == Kind::A && energy <= 0.0 {
            life.died = Some(t);
            break;
        }
        // 稳定判定与扰动
        calm = if energy >= THETA { calm + 1 } else { 0 };
        let calib = kind == Kind::B && yoke.is_empty();
        if calm >= stable() && !calib {
            let took = t + 1 - stable() - phase_start;
            if phase == 0 {
                life.learn = Some(took);
            } else {
                life.recover[phase - 1] = Some(took);
            }
            if verbose {
                println!("  {kind:?} 第 {t} 步 阶段 {phase} 稳定，用了 {took} 步，参数 {:?}", p.map(|v| (v * 100.0).round() / 100.0));
            }
            if phase == 3 {
                break;
            }
            phase += 1;
            phase_start = t + 1;
            calm = 0;
            match phase {
                1 => swap = true,
                2 => weak = true,
                _ => {
                    world.food.truncate(3);
                    world.patch = Some((world.rng.uniform() * SIZE, world.rng.uniform() * SIZE));
                    for k in 0..world.food.len() {
                        world.food[k] = world.spot();
                    }
                }
            }
        } else if t - phase_start >= CAP || (kind == Kind::B && yoke.is_empty() && t >= 5000) {
            if yoke.is_empty() && kind == Kind::B {
                println!("  冻结参数 {:?}：5000 步吃了 {eaten} 块，阶段 {phase}", p.map(|v| (v * 100.0).round() / 100.0));
                break;
            }
            if verbose {
                println!("  {kind:?} 阶段 {phase} 超过 {CAP} 步没稳定");
            }
            break;
        }
    }
    if verbose && life.died.is_some() {
        println!("  {kind:?} 能量归零，停止于第 {} 步", life.died.unwrap());
    }
    (life, jumps)
}

/// 单边置换检验：a 的恢复步数是否系统性地少于 b（没恢复记为 CAP+1）。返回 p 值。
fn perm_test(a: &[usize], b: &[usize]) -> f64 {
    let mean = |v: &[usize]| v.iter().sum::<usize>() as f64 / v.len() as f64;
    let observed = mean(b) - mean(a);
    let mut all: Vec<usize> = a.iter().chain(b).copied().collect();
    let mut rng = Rng::new(12345, 9);
    let n = 10_000;
    let mut hits = 0;
    for _ in 0..n {
        for i in (1..all.len()).rev() {
            all.swap(i, (rng.next() % (i as u64 + 1)) as usize);
        }
        let (x, y) = all.split_at(a.len());
        if mean(y) - mean(x) >= observed {
            hits += 1;
        }
    }
    (hits + 1) as f64 / (n + 1) as f64
}

fn median(v: &[usize]) -> String {
    let mut s = v.to_vec();
    s.sort();
    let m = s[s.len() / 2];
    if m > CAP { "未恢复".into() } else { m.to_string() }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    if mode == "calib" {
        // 校准：冻结参数（B 组、不给漂移），看 5000 步吃多少。INIT 指定参数，否则用种子的随机参数。
        for seed in 1..=10 {
            live(Kind::B, seed, &[], false);
        }
        return;
    }
    if mode == "tune" {
        // 调参：只用种子 101–120，只看"初始学会"，不看扰动后的恢复。
        let kind = if std::env::args().nth(2).as_deref() == Some("R") { Kind::R } else { Kind::A };
        let learned: Vec<usize> = (101..=120).filter_map(|s| live(kind, s, &[], false).0.learn).collect();
        let mut v = learned.clone();
        v.sort();
        println!("{kind:?} 学会 {}/20，用时中位数 {:?}", learned.len(), v.get(v.len() / 2));
        return;
    }
    let pilot = mode == "pilot";
    let seeds = if pilot { 3 } else { SEEDS };
    let show = |o: Option<usize>| o.map_or("未".to_string(), |v| v.to_string());
    // rec[组][扰动] = 每个种子的恢复步数
    let mut rec: Vec<[Vec<usize>; 3]> = vec![Default::default(), Default::default(), Default::default()];
    println!("种子 组  学会  对调  弱轮  食物  归零");
    for seed in 1..=seeds {
        if pilot {
            println!("== 种子 {seed} ==");
        }
        let (a, jumps) = live(Kind::A, seed, &[], pilot);
        let (b, _) = live(Kind::B, seed, &jumps, pilot);
        let (r, _) = live(Kind::R, seed, &[], pilot);
        for (g, (kind, l)) in [(Kind::A, &a), (Kind::B, &b), (Kind::R, &r)].into_iter().enumerate() {
            println!(
                "{seed:>4} {kind:?} {:>6} {:>5} {:>5} {:>5} {:>5}",
                show(l.learn), show(l.recover[0]), show(l.recover[1]), show(l.recover[2]), show(l.died)
            );
            for k in 0..3 {
                rec[g][k].push(l.recover[k].unwrap_or(CAP + 1));
            }
        }
    }
    if pilot {
        return;
    }
    let names = ["传感器对调", "右轮减半", "食物变少集中"];
    let (mut manip, mut claim) = (0, 0);
    println!("\n扰动          中位数 A / B / R          A 快于 B 的 p   A 快于 R 的 p");
    for k in 0..3 {
        let (pab, par) = (perm_test(&rec[0][k], &rec[1][k]), perm_test(&rec[0][k], &rec[2][k]));
        manip += (pab < 0.05) as usize;
        claim += (par < 0.05) as usize;
        println!("{:<10} {:>8} / {:>8} / {:>8}   {pab:>10.4}   {par:>10.4}", names[k], median(&rec[0][k]), median(&rec[1][k]), median(&rec[2][k]));
    }
    println!("\n操纵检查（A 明显快于 B 的扰动 ≥ 2 种）：{}", if manip >= 2 { "通过" } else { "未通过，实验无效" });
    println!("论断（A 明显快于 R 的扰动 ≥ 2 种）：{}", if claim >= 2 { "站住" } else { "被推翻" });
}
