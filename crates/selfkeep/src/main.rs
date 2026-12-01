//! 石堆 03：由自己的状态决定什么时候改变自己。（石堆 02 的代码在提交 7fe9da1）
//!
//! 左右对称的 Braitenberg 小车：两个传感器、两个轮子、3 个参数（同侧、交叉、偏置）。
//! 三组都不会死，搜索方式相同（在当前参数附近随机跳一步），只差"什么时候跳"：
//!   H 看自己的状态：能量水平低于阈值时跳，低得越多越常跳。
//!   B 配对（B′）：跳的时刻逐步照抄 H，方向来自自己的随机数。
//!   R 看奖励（R′）：最近的平均奖励（吃进的能量 − 消耗，不截断）为负时跳，负得越多越常跳。
//!
//! 每辆车先学到稳定，然后从这个状态分别复制三份，各施加一种扰动，记录多少步重新稳定。
//!
//!   cargo run -p selfkeep --release              正式实验（种子 2001–2100）
//!   cargo run -p selfkeep --release -- check     设计自检（种子 101–120）
//!   cargo run -p selfkeep --release -- tune H    调参（种子 101–120，只看初始学会）
//!   cargo run -p selfkeep --release -- calib     校准世界：冻结参数的小车 5000 步吃多少（INIT=3 个参数）

use std::f64::consts::PI;

const SIZE: f64 = 100.0; // 世界边长（上下左右相连）
const EAT_R: f64 = 4.0;
const DECAY: f64 = 0.0005; // 每步消耗
const FOOD_N: usize = 3; // 食物少：乱跑很难碰到，会追的照样找得到
const FOOD_E: f64 = 0.05; // 每块食物：要稳定约需每 100 步吃一块（好设计约每 50 步一块）
const THETA: f64 = 0.5; // A 的阈值，也是"稳定"的标准
const STABLE: usize = (2.0 * THETA / DECAY) as usize; // 连续 2000 步不低于阈值算稳定
const CAP: usize = 20_000; // 每个阶段最多等这么多步
const NOISE: f64 = 0.1; // 轮子的动作噪声
const SPAN: f64 = 3.0; // 参数范围 [-SPAN, SPAN]
const PERTURB: [&str; 3] = ["左右轮对调", "传感器取反", "食物变少集中"];

fn param(name: &str, default: f64) -> f64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[derive(Clone)]
struct Rng(u64);
impl Rng {
    fn new(seed: u64, stream: u64) -> Self {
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
    H,
    B,
    R,
}

/// 环面上从 a 指向 b 的最短位移。
fn delta(a: f64, b: f64) -> f64 {
    let d = b - a;
    d - SIZE * (d / SIZE).round()
}

#[derive(Clone)]
struct Car {
    kind: Kind,
    q: [f64; 3], // 对称小车：[同侧连接, 交叉连接, 偏置]
    x: f64,
    y: f64,
    h: f64,
    energy: f64,
    rbar: f64, // R 的平均奖励
    food: Vec<(f64, f64)>,
    patch: Option<(f64, f64)>,
    world: Rng,
    noise: Rng,
    draw: Rng,
    swap_wheels: bool,
    invert: bool,
    eaten: usize,
    jumps: usize,
    steps_used: usize, // 上一次 settle 跑了多少步
}

impl Car {
    fn new(kind: Kind, seed: u64) -> Self {
        let mut init = Rng::new(seed, 1);
        let mut c = Car {
            kind,
            q: std::array::from_fn(|_| init.uniform() * 2.0 - 1.0),
            x: init.uniform() * SIZE,
            y: init.uniform() * SIZE,
            h: init.uniform() * 2.0 * PI,
            energy: 1.0,
            rbar: 0.0,
            food: vec![],
            patch: None,
            world: Rng::new(seed, 2),
            noise: Rng::new(seed, 3),
            draw: Rng::new(seed, if kind == Kind::B { 5 } else { 4 }),
            swap_wheels: false,
            invert: false,
            eaten: 0,
            jumps: 0,
            steps_used: 0,
        };
        c.food = (0..FOOD_N).map(|_| c.spot()).collect();
        c
    }

    fn spot(&mut self) -> (f64, f64) {
        let (u, v) = (self.world.uniform(), self.world.uniform());
        match self.patch {
            None => (u * SIZE, v * SIZE),
            Some((px, py)) => ((px + u * 40.0) % SIZE, (py + v * 40.0) % SIZE),
        }
    }

    fn perturb(&mut self, k: usize) {
        match k {
            0 => self.swap_wheels = true,
            1 => self.invert = true,
            _ => {
                self.food.truncate(2);
                self.patch = Some((self.world.uniform() * SIZE, self.world.uniform() * SIZE));
                for i in 0..2 {
                    self.food[i] = self.spot();
                }
            }
        }
    }

    /// 走一步。yoked = B 这一步是否跳。返回这一步是否跳。
    fn step(&mut self, yoked: bool, plast: f64, tau: f64) -> bool {
        // 感知：两个传感器朝向左前、右前 45°。
        let mut s = [0.0f64; 2];
        for (i, side) in [1.0, -1.0].into_iter().enumerate() {
            let axis = self.h + side * PI / 4.0;
            for &(fx, fy) in &self.food {
                let (dx, dy) = (delta(self.x, fx), delta(self.y, fy));
                let d = (dx * dx + dy * dy).sqrt().max(1e-9);
                s[i] += ((dx * axis.cos() + dy * axis.sin()) / d).max(0.0) * (-d / 30.0).exp();
            }
            if self.invert {
                s[i] = -s[i];
            }
        }
        // 行动：m[0] 左轮，m[1] 右轮。
        let [a, c, b] = self.q;
        let p = [a, c, c, a, b, b];
        let mut m: [f64; 2] =
            std::array::from_fn(|i| ((p[2 * i] * s[0] + p[2 * i + 1] * s[1] + p[4 + i]).tanh() + NOISE * self.noise.normal()).clamp(-1.0, 1.0));
        if self.swap_wheels {
            m.swap(0, 1);
        }
        self.h += (m[1] - m[0]) * 0.3;
        let v = (m[0] + m[1]) / 2.0;
        self.x = (self.x + v * self.h.cos()).rem_euclid(SIZE);
        self.y = (self.y + v * self.h.sin()).rem_euclid(SIZE);

        // 能量
        let mut intake = 0.0;
        self.energy -= DECAY;
        for k in 0..self.food.len() {
            let (fx, fy) = self.food[k];
            if delta(self.x, fx).hypot(delta(self.y, fy)) < EAT_R {
                self.energy += FOOD_E;
                intake += FOOD_E;
                self.eaten += 1;
                self.food[k] = self.spot();
            }
        }
        self.energy = self.energy.clamp(0.0, 1.0);

        // 什么时候重抽：四组唯一的区别
        let u = self.draw.uniform();
        let jump = match self.kind {
            Kind::H => self.energy < THETA && u < plast * (THETA - self.energy) / THETA,
            Kind::B => yoked,
            Kind::R => {
                // 奖励 = 吃进的能量 − 消耗，不受能量上限截断（石堆 02 里 R 在吃饱时吃了这个亏）。
                self.rbar += (intake - DECAY - self.rbar) / tau;
                u < plast * (-self.rbar / DECAY).clamp(0.0, 1.0)
            }
        };
        if jump {
            self.jumps += 1;
            // 在当前参数附近随机跳一步（Di Paolo 式），不是整组重抽：找到的好区域不会一下子全丢。
            let size = param("JUMP", 1.0);
            for v in self.q.iter_mut() {
                *v = (*v + size * self.draw.normal()).clamp(-SPAN, SPAN);
            }
        }
        jump
    }

    /// 跑到稳定为止（B、R 用），返回进入稳定前用了多少步（None = 超时）。
    fn settle(&mut self, yoke: &[bool]) -> (Option<usize>, Vec<bool>) {
        let (plast, tau) = match self.kind {
            Kind::R => (param("PLAST_R", 0.01), param("TAU", 100.0)),
            _ => (param("PLAST", 0.003), 0.0),
        };
        let (mut calm, mut jumps) = (0, vec![]);
        for t in 0..CAP + STABLE {
            jumps.push(self.step(yoke.get(t).copied().unwrap_or(false), plast, tau));
            self.steps_used = t + 1;
            calm = if self.energy >= THETA { calm + 1 } else { 0 };
            if calm >= STABLE {
                return (Some(t + 1 - STABLE), jumps);
            }
        }
        (None, jumps)
    }
}

/// 一个种子：三组各自学到稳定，再各自分三支施加扰动。
/// 返回 [组][0=学会, 1..=3 扰动] 的步数，以及自检用的 (H 跳的次数, B 在自己那段时间里应抄的次数, B 实际跳的次数, B 是否用完了记录)。
fn run_seed(seed: u64) -> ([[Option<usize>; 4]; 3], Vec<(usize, usize, usize, bool)>) {
    let mut out = [[None; 4]; 3];
    let mut audit = vec![];
    // H 先跑：学会阶段，再三个分支。保存它的状态（稳定那一刻）和每段的跳的记录。
    let mut h = Car::new(Kind::H, seed);
    let (learn_h, yoke0, h_stable) = settle_keep(&mut h);
    out[0][0] = learn_h;
    let mut yokes = vec![vec![]; 3];
    if let Some(state) = &h_stable {
        for k in 0..3 {
            let mut c = state.clone();
            c.perturb(k);
            let (rec, jumps, _) = settle_keep(&mut c);
            out[0][k + 1] = rec;
            yokes[k] = jumps;
        }
    }
    for (g, kind) in [(1, Kind::B), (2, Kind::R)] {
        let mut car = Car::new(kind, seed);
        let before = car.jumps;
        let (learned, used) = (car.settle(&yoke0).0, car.steps_used);
        if kind == Kind::B {
            let owed = yoke0.iter().take(used).filter(|&&j| j).count();
            audit.push((yoke0.iter().filter(|&&j| j).count(), owed, car.jumps - before, used > yoke0.len()));
        }
        out[g][0] = learned;
        if learned.is_none() {
            continue;
        }
        for k in 0..3 {
            let mut c = car.clone();
            c.perturb(k);
            out[g][k + 1] = c.settle(&yokes[k]).0;
        }
    }
    (out, audit)
}

/// H 专用：跑满整个窗口记录跳的时刻，同时保存它第一次稳定时的状态（扰动从这里开始）。
fn settle_keep(h: &mut Car) -> (Option<usize>, Vec<bool>, Option<Car>) {
    let plast = param("PLAST", 0.003);
    let (mut calm, mut jumps, mut done, mut snap) = (0, vec![], None, None);
    for t in 0..CAP + STABLE {
        jumps.push(h.step(false, plast, 0.0));
        calm = if h.energy >= THETA { calm + 1 } else { 0 };
        if done.is_none() && calm >= STABLE {
            done = Some(t + 1 - STABLE);
            snap = Some(h.clone());
        }
    }
    (done, jumps, snap)
}

/// 单边置换检验：a 的步数是否系统性地少于 b。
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
        hits += (mean(y) - mean(x) >= observed) as usize;
    }
    (hits + 1) as f64 / (n + 1) as f64
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("calib") => {
            for seed in 1..=10 {
                let mut c = Car::new(Kind::B, seed); // B 不给跳的信号 = 参数冻结
                if let Ok(v) = std::env::var("INIT") {
                    let v: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if v.len() == 3 {
                        c.q.copy_from_slice(&v);
                    }
                }
                for _ in 0..5000 {
                    c.step(false, 0.0, 1.0);
                }
                print!("{} ", c.eaten);
            }
            println!("（5000 步约需 {:.0} 块）", 5000.0 * DECAY / FOOD_E);
        }
        Some("tune") => {
            let learned: Vec<usize> = match args.get(1).map(String::as_str) {
                Some("R") => (101..=120).filter_map(|s| Car::new(Kind::R, s).settle(&[]).0).collect(),
                _ => (101..=120).filter_map(|s| settle_keep(&mut Car::new(Kind::H, s)).0).collect(),
            };
            let mut v = learned;
            v.sort();
            println!("学会 {}/20，用时中位数 {:?}", v.len(), v.get(v.len() / 2));
        }
        Some("check") => {
            // 设计自检 1、2：B 实际跳的次数 = 它那段时间里 H 跳的次数；B 从不用完 H 的记录。
            let mut ok = true;
            for seed in 101..=120 {
                let (_, audit) = run_seed(seed);
                for (h_total, owed, done, ran_out) in audit {
                    println!("种子 {seed}：H 一共跳 {h_total} 次，B 那段时间应抄 {owed} 次，实际跳 {done} 次，记录用完：{ran_out}");
                    ok &= owed == done && !ran_out;
                }
            }
            println!("自检 1、2：{}", if ok { "通过" } else { "未通过" });
        }
        _ => {
            let seeds: Vec<u64> = (2001..=2100).collect();
            let all: Vec<_> = seeds.iter().map(|&s| run_seed(s).0).collect();
            let fail = CAP + 1;
            let col = |g: usize, k: usize| -> Vec<usize> { all.iter().map(|r| r[g][k].unwrap_or(fail)).collect() };
            let ok = |g: usize, k: usize| all.iter().filter(|r| r[g][k].is_some()).count();
            let med = |v: Vec<usize>| {
                let mut v = v;
                v.sort();
                let m = v[v.len() / 2];
                if m > CAP { "未恢复".to_string() } else { m.to_string() }
            };
            println!("{} 个种子。成功数（中位步数）", seeds.len());
            println!("{:<12} {:>16} {:>16} {:>16}", "", "H 看自己的状态", "B′ 配对", "R′ 看奖励");
            for k in 0..4 {
                let name = if k == 0 { "初始学会" } else { PERTURB[k - 1] };
                print!("{name:<12}");
                for g in 0..3 {
                    print!(" {:>8}（{:>6}）", ok(g, k), med(col(g, k)));
                }
                println!();
            }
            let (mut vs_b, mut vs_r) = (0, 0);
            println!("\n扰动          H 快于 B′ 的 p   H 快于 R′ 的 p");
            for k in 1..4 {
                let (hb, hr) = (perm_test(&col(0, k), &col(1, k)), perm_test(&col(0, k), &col(2, k)));
                vs_b += (hb < 0.05) as usize;
                vs_r += (hr < 0.05) as usize;
                println!("{:<12} {hb:>12.4} {hr:>14.4}", PERTURB[k - 1]);
            }
            println!("\nH 明显快于 B′ 的扰动：{vs_b}/3；明显快于 R′：{vs_r}/3");
            println!("论断（两项都 ≥ 2）：{}", if vs_b >= 2 && vs_r >= 2 { "站住" } else { "被推翻" });
        }
    }
}
