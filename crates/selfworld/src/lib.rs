//! 石堆 04：分清我和世界（实验本体）。
//!
//! 世界、小车和三组身体模型的全部规则都在这里；命令行入口在 main.rs，
//! 网页版（WebAssembly）的接口在 wasm.rs。三者用的是同一份代码。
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

#[cfg(target_arch = "wasm32")]
mod wasm;

use std::f64::consts::PI;

pub const SIZE: f64 = 100.0;
pub const EAT_R: f64 = 4.0;
pub const FOOD_N: usize = 3;
pub const DECAY: f64 = 0.0005;
pub const FOOD_E: f64 = 0.05;
pub const THETA: f64 = 0.5;
pub const STABLE: usize = (2.0 * THETA / DECAY) as usize;
pub const CAP: usize = 20_000;
pub const NOISE: f64 = 0.1;
pub const SPAN: f64 = 3.0;
pub const JUMP: f64 = 1.0; // 以下三个是石堆 03 为 R′ 调好的值
pub const PLAST: f64 = 0.01;
pub const TAU: f64 = 100.0;
pub const ETA: f64 = 0.02; // 身体模型的学习率（预先定死）
pub const TURN: f64 = 0.3;
/// 正常身体：[转向, 前进] = A0 × [左轮, 右轮]
pub const A0: [[f64; 2]; 2] = [[-TURN, TURN], [0.5, 0.5]];
pub const PERTURB: [&str; 4] = ["左右轮对调", "右轮反转", "水流", "食物变少集中"];

#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut r = Rng(seed ^ stream.wrapping_mul(0xD1B5_4A32_D192_ED03));
        r.0 = r.next();
        r
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform().max(1e-12), self.uniform());
        (-2.0 * u.ln()).sqrt() * (2.0 * PI * v).cos()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    R,
    S,
    S0,
}

pub fn delta(a: f64, b: f64) -> f64 {
    let d = b - a;
    d - SIZE * (d / SIZE).round()
}

#[derive(Clone)]
pub struct Car {
    pub kind: Kind,
    pub q: [f64; 3], // [同侧连接, 交叉连接, 偏置]
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub energy: f64,
    pub rbar: f64,
    pub food: Vec<(f64, f64)>,
    pub patch: Option<(f64, f64)>,
    pub world: Rng,
    pub noise: Rng,
    pub draw: Rng,
    // 身体和世界的真实状态（小车看不到）
    pub swap: bool,
    pub reverse_right: bool,
    pub current: f64, // 水流：每步额外转的角度
    // 小车对自己身体的模型
    pub a: [[f64; 2]; 2],
    pub c: f64,
    pub eaten: usize,
}

impl Car {
    pub fn new(kind: Kind, seed: u64) -> Self {
        let mut init = Rng::new(seed, 1);
        let mut car = Car {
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
            draw: Rng::new(seed, 4),
            swap: false,
            reverse_right: false,
            current: 0.0,
            a: A0,
            c: 0.0,
            eaten: 0,
        };
        car.food = (0..FOOD_N).map(|_| car.spot()).collect();
        car
    }

    pub fn spot(&mut self) -> (f64, f64) {
        let (u, v) = (self.world.uniform(), self.world.uniform());
        match self.patch {
            None => (u * SIZE, v * SIZE),
            Some((px, py)) => ((px + u * 40.0) % SIZE, (py + v * 40.0) % SIZE),
        }
    }

    pub fn perturb(&mut self, k: usize, current: f64) {
        match k {
            0 => self.swap = true,
            1 => self.reverse_right = true,
            2 => self.current = current,
            _ => {
                self.food.truncate(2);
                self.patch = Some((self.world.uniform() * SIZE, self.world.uniform() * SIZE));
                for i in 0..2 {
                    self.food[i] = self.spot();
                }
            }
        }
    }

    /// 用身体模型把"想要的轮子指令"换算成"实际发出的指令"。
    pub fn invert(&self, m: [f64; 2]) -> [f64; 2] {
        if self.kind == Kind::R {
            return m;
        }
        // 正常身体下这组指令会产生的运动，就是想要的运动。
        let want = [A0[0][0] * m[0] + A0[0][1] * m[1], A0[1][0] * m[0] + A0[1][1] * m[1]];
        let want = if self.kind == Kind::S { [want[0] - self.c, want[1]] } else { want };
        let [[p, q], [r, s]] = self.a;
        let det = p * s - q * r;
        if det.abs() < 1e-3 {
            return m;
        }
        [((s * want[0] - q * want[1]) / det).clamp(-1.0, 1.0), ((-r * want[0] + p * want[1]) / det).clamp(-1.0, 1.0)]
    }

    pub fn step(&mut self) {
        // 感知食物
        let mut s = [0.0f64; 2];
        for (i, side) in [1.0, -1.0].into_iter().enumerate() {
            let axis = self.h + side * PI / 4.0;
            for &(fx, fy) in &self.food {
                let (dx, dy) = (delta(self.x, fx), delta(self.y, fy));
                let d = (dx * dx + dy * dy).sqrt().max(1e-9);
                s[i] += ((dx * axis.cos() + dy * axis.sin()) / d).max(0.0) * (-d / 30.0).exp();
            }
        }
        // 策略给出想要的轮子指令，身体模型换算成实际发出的指令
        let [same, cross, bias] = self.q;
        let pre = [same * s[0] + cross * s[1] + bias, cross * s[0] + same * s[1] + bias];
        let m: [f64; 2] = std::array::from_fn(|i| (pre[i].tanh() + NOISE * self.noise.normal()).clamp(-1.0, 1.0));
        let sent = self.invert(m);

        // 真实身体
        let mut wheel = sent;
        if self.swap {
            wheel.swap(0, 1);
        }
        if self.reverse_right {
            wheel[1] = -wheel[1];
        }
        let turn = TURN * (wheel[1] - wheel[0]) + self.current;
        let v = (wheel[0] + wheel[1]) / 2.0;
        self.h += turn;
        self.x = (self.x + v * self.h.cos()).rem_euclid(SIZE);
        self.y = (self.y + v * self.h.sin()).rem_euclid(SIZE);

        // 比较器：用本体感觉（实际的转向、前进）修正身体模型
        if self.kind != Kind::R {
            let felt = [turn, v];
            for i in 0..2 {
                let pred = self.a[i][0] * sent[0] + self.a[i][1] * sent[1] + if i == 0 && self.kind == Kind::S { self.c } else { 0.0 };
                let err = felt[i] - pred;
                self.a[i][0] += ETA * err * sent[0];
                self.a[i][1] += ETA * err * sent[1];
                if i == 0 && self.kind == Kind::S {
                    self.c += ETA * err;
                }
            }
        }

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

        // R′ 式学习：平均奖励为负时在当前参数附近跳一步（三组相同）
        self.rbar += (intake - DECAY - self.rbar) / TAU;
        if self.draw.uniform() < PLAST * (-self.rbar / DECAY).clamp(0.0, 1.0) {
            for v in self.q.iter_mut() {
                *v = (*v + JUMP * self.draw.normal()).clamp(-SPAN, SPAN);
            }
        }
    }

    /// 跑到稳定为止，返回进入稳定前用了多少步（None = 超时）。
    pub fn settle(&mut self) -> Option<usize> {
        let mut calm = 0;
        for t in 0..CAP + STABLE {
            self.step();
            calm = if self.energy >= THETA { calm + 1 } else { 0 };
            if calm >= STABLE {
                return Some(t + 1 - STABLE);
            }
        }
        None
    }
}

/// 一个种子：三组各自学到稳定，再各自分四支施加扰动。[组][0=学会, 1..=4 扰动]
pub fn run_seed(seed: u64, current: f64) -> ([[Option<usize>; 5]; 3], Vec<Car>) {
    let mut out = [[None; 5]; 3];
    let mut learned_cars = vec![];
    for (g, kind) in [Kind::R, Kind::S, Kind::S0].into_iter().enumerate() {
        let mut car = Car::new(kind, seed);
        out[g][0] = car.settle();
        learned_cars.push(car.clone());
        if out[g][0].is_none() {
            continue;
        }
        for k in 0..4 {
            let mut c = car.clone();
            c.perturb(k, current);
            out[g][k + 1] = c.settle();
        }
    }
    (out, learned_cars)
}

pub fn perm_test(a: &[usize], b: &[usize]) -> f64 {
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

pub fn fmt_model(c: &Car) -> String {
    let a = c.a;
    format!("A=[[{:+.2} {:+.2}] [{:+.2} {:+.2}]] c={:+.3}", a[0][0], a[0][1], a[1][0], a[1][1], c.c)
}
