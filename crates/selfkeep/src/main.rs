//! 石堆 02b：维持的必须是自己。（第一轮的代码在提交 766d6d9）
//!
//! 左右对称的 Braitenberg 小车：两个传感器、两个轮子、3 个参数（同侧、交叉、偏置）。
//! 四组用完全相同的搜索方式（在当前参数附近随机跳一步），只差"什么时候跳"和"会不会死"：
//!   A 维持自己：能量水平低于阈值时跳，低得越多越常跳；能量归零就停止。
//!   B 配对对照：跳的时刻照抄 A，跳的方向来自自己的随机数；不会停止。
//!   R 追求奖励：最近的平均奖励（能量变化）为负时跳，负得越多越常跳；不会停止。
//!   I 不死的 A：探索性，不进判定。
//!
//! 每辆车先学到稳定，然后从这个状态分别复制三份，各施加一种扰动，记录多少步重新稳定。
//!
//!   cargo run -p selfkeep --release              正式实验（种子 1001–1100）
//!   cargo run -p selfkeep --release -- tune A    调参（种子 101–120，只看初始学会）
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
    A,
    B,
    R,
    I,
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

    /// 走一步。yoked = B 这一步是否重抽。返回这一步是否重抽；能量归零的 A 返回 Err。
    fn step(&mut self, yoked: bool, plast: f64, tau: f64) -> Result<bool, ()> {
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
        let before = self.energy;
        self.energy -= DECAY;
        for k in 0..self.food.len() {
            let (fx, fy) = self.food[k];
            if delta(self.x, fx).hypot(delta(self.y, fy)) < EAT_R {
                self.energy += FOOD_E;
                self.eaten += 1;
                self.food[k] = self.spot();
            }
        }
        self.energy = self.energy.clamp(0.0, 1.0);

        // 什么时候重抽：四组唯一的区别
        let u = self.draw.uniform();
        let jump = match self.kind {
            Kind::A | Kind::I => self.energy < THETA && u < plast * (THETA - self.energy) / THETA,
            Kind::B => yoked,
            Kind::R => {
                self.rbar += (self.energy - before - self.rbar) / tau;
                u < plast * (-self.rbar / DECAY).clamp(0.0, 1.0)
            }
        };
        if jump {
            // 在当前参数附近随机跳一步（Di Paolo 式），不是整组重抽：找到的好区域不会一下子全丢。
            let size = param("JUMP", 0.3);
            for v in self.q.iter_mut() {
                *v = (*v + size * self.draw.normal()).clamp(-SPAN, SPAN);
            }
        }
        if self.kind == Kind::A && self.energy <= 0.0 {
            return Err(());
        }
        Ok(jump)
    }

    /// 跑到稳定为止。返回 (用了多少步才进入稳定，None = 死了或超时；每一步是否重抽)。
    fn settle(&mut self, yoke: &[bool]) -> (Option<usize>, Vec<bool>) {
        let (plast, tau) = match self.kind {
            Kind::R => (param("PLAST_R", 0.01), param("TAU", 1000.0)),
            _ => (param("PLAST", 0.03), 0.0),
        };
        let (mut calm, mut jumps) = (0, vec![]);
        for t in 0..CAP + STABLE {
            match self.step(yoke.get(t).copied().unwrap_or(false), plast, tau) {
                Err(()) => return (None, jumps),
                Ok(j) => jumps.push(j),
            }
            calm = if self.energy >= THETA { calm + 1 } else { 0 };
            if calm >= STABLE {
                return (Some(t + 1 - STABLE), jumps);
            }
        }
        (None, jumps)
    }
}

/// 一个种子：四组各自学到稳定，再各自分三支施加扰动。返回 [组][0=学会, 1..=3 扰动] 的步数。
fn run_seed(seed: u64) -> [[Option<usize>; 4]; 4] {
    let mut out = [[None; 4]; 4];
    let mut a = Car::new(Kind::A, seed);
    let (learn_a, yoke0) = a.settle(&[]);
    let mut yokes: Vec<Vec<bool>> = vec![vec![]; 3];
    for (g, kind) in [Kind::A, Kind::B, Kind::R, Kind::I].into_iter().enumerate() {
        let mut car = if kind == Kind::A { a.clone() } else { Car::new(kind, seed) };
        let learned = if kind == Kind::A { learn_a } else { car.settle(&yoke0).0 };
        out[g][0] = learned;
        if learned.is_none() {
            continue;
        }
        for k in 0..3 {
            let mut c = car.clone();
            c.perturb(k);
            let (rec, jumps) = c.settle(&yokes[k]);
            if kind == Kind::A {
                yokes[k] = jumps;
            }
            out[g][k + 1] = rec;
        }
    }
    out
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
                let mut c = Car::new(Kind::B, seed); // B 不给重抽信号 = 参数冻结
                if let Ok(v) = std::env::var("INIT") {
                    let v: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if v.len() == 3 {
                        c.q.copy_from_slice(&v);
                    }
                }
                for _ in 0..5000 {
                    let _ = c.step(false, 0.0, 1.0);
                }
                print!("{} ", c.eaten);
            }
            println!("（5000 步约需 {:.0} 块）", 5000.0 * DECAY / FOOD_E);
        }
        Some("tune") => {
            let kind = match args.get(1).map(String::as_str) {
                Some("R") => Kind::R,
                Some("I") => Kind::I,
                _ => Kind::A,
            };
            let mut v: Vec<usize> = (101..=120).filter_map(|s| Car::new(kind, s).settle(&[]).0).collect();
            v.sort();
            println!("{kind:?} 学会 {}/20，用时中位数 {:?}", v.len(), v.get(v.len() / 2));
        }
        _ => {
            let seeds: Vec<u64> = (1001..=1100).collect();
            let all: Vec<_> = seeds.iter().map(|&s| run_seed(s)).collect();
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
            println!("{:<12} {:>16} {:>16} {:>16} {:>16}", "", "A 维持自己", "B 配对", "R 追求奖励", "I 不死的A");
            for k in 0..4 {
                let name = if k == 0 { "初始学会" } else { PERTURB[k - 1] };
                print!("{name:<12}");
                for g in 0..4 {
                    print!(" {:>8}（{:>6}）", ok(g, k), med(col(g, k)));
                }
                println!();
            }
            let (mut manip, mut claim) = (0, 0);
            println!("\n扰动          A 快于 B 的 p   A 快于 R 的 p   （探索）A 快于 I 的 p   I 快于 R 的 p");
            for k in 1..4 {
                let (ab, ar) = (perm_test(&col(0, k), &col(1, k)), perm_test(&col(0, k), &col(2, k)));
                let (ai, ir) = (perm_test(&col(0, k), &col(3, k)), perm_test(&col(3, k), &col(2, k)));
                manip += (ab < 0.05) as usize;
                claim += (ar < 0.05) as usize;
                println!("{:<12} {ab:>12.4} {ar:>14.4} {ai:>20.4} {ir:>14.4}", PERTURB[k - 1]);
            }
            println!("\n操纵检查（A 明显快于 B 的扰动 ≥ 2 种）：{}", if manip >= 2 { "通过" } else { "未通过，实验无效" });
            println!("论断（A 明显快于 R 的扰动 ≥ 2 种）：{}", if claim >= 2 { "站住" } else { "被推翻" });
        }
    }
}
