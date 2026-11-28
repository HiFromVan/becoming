//! 引力 — 最简单的吸引
//!
//! 一个粒子，一个质量中心，一条定律：
//! F = G * m / r²，方向指向中心。
//!
//! 这是宇宙第一次知道"距离"意味着什么。
//!
//! N 体版本：多个粒子互相吸引，观察自发涌现的结构。

use core::rule::Rule;
use serde::{Deserialize, Serialize};

/// 粒子的状态：位置 + 上一步位置
///
/// Verlet 积分不需要速度作为基本量——
/// 速度从两步位置之差中自然浮现。
/// 但我们仍然存它，方便读取。
#[derive(Clone, Serialize, Deserialize)]
pub struct ParticleState {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// 上一步的位置，Verlet 积分所需
    pub prev_x: f32,
    pub prev_y: f32,
}

/// 引力规则
///
/// 质量中心固定在原点，粒子绕它运动。
/// G 是引力常数，mass 是中心质量。
pub struct Gravity {
    pub g: f32,
    pub mass: f32,
}

impl Gravity {
    pub fn new(g: f32, mass: f32) -> Self {
        Self { g, mass }
    }
}

impl Rule for Gravity {
    type State = ParticleState;

    fn step(&self, state: &Self::State, dt: f32) -> Self::State {
        let r2 = state.x * state.x + state.y * state.y;
        let r = r2.sqrt().max(1e-4);

        let a = self.g * self.mass / r2;
        let ax = -a * state.x / r;
        let ay = -a * state.y / r;

        // Verlet 积分：x(t+dt) = 2*x(t) - x(t-dt) + a*dt²
        let next_x = 2.0 * state.x - state.prev_x + ax * dt * dt;
        let next_y = 2.0 * state.y - state.prev_y + ay * dt * dt;

        // 速度从位置差估算（用于输出，不参与积分）
        let vx = (next_x - state.prev_x) / (2.0 * dt);
        let vy = (next_y - state.prev_y) / (2.0 * dt);

        ParticleState {
            x: next_x,
            y: next_y,
            vx,
            vy,
            prev_x: state.x,
            prev_y: state.y,
        }
    }

    fn name(&self) -> &str {
        "gravity"
    }
}

// ── N 体 ──────────────────────────────────────────────────────────────────────

/// 单个粒子的状态（N 体系统中的一员）
#[derive(Clone, Serialize, Deserialize)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub prev_x: f32,
    pub prev_y: f32,
    pub mass: f32,
}

impl Body {
    pub fn new(x: f32, y: f32, vx: f32, vy: f32, mass: f32, dt: f32) -> Self {
        Self { x, y, prev_x: x - vx * dt, prev_y: y - vy * dt, mass }
    }

    /// 从两步位置差估算速度（不参与积分，仅用于渲染）
    pub fn speed(&self, dt: f32) -> f32 {
        let vx = (self.x - self.prev_x) / (2.0 * dt);
        let vy = (self.y - self.prev_y) / (2.0 * dt);
        (vx * vx + vy * vy).sqrt()
    }
}

/// N 体系统的状态
#[derive(Clone, Serialize, Deserialize)]
pub struct NBodyState {
    pub bodies: Vec<Body>,
}

/// N 体引力规则
///
/// 每个粒子受所有其他粒子的引力，Verlet 积分。
/// softening 参数避免近距离时力爆炸：用 r² + ε² 代替 r²。
pub struct NBodyGravity {
    pub g: f32,
    pub softening: f32,
}

impl NBodyGravity {
    pub fn new(g: f32, softening: f32) -> Self {
        Self { g, softening }
    }
}

impl Rule for NBodyGravity {
    type State = NBodyState;

    fn step(&self, state: &Self::State, dt: f32) -> Self::State {
        let n = state.bodies.len();
        let eps2 = self.softening * self.softening;
        let dt2 = dt * dt;

        let mut next_bodies = state.bodies.clone();

        for i in 0..n {
            let bi = &state.bodies[i];
            let mut ax = 0.0_f32;
            let mut ay = 0.0_f32;

            for j in 0..n {
                if i == j { continue; }
                let bj = &state.bodies[j];
                let dx = bj.x - bi.x;
                let dy = bj.y - bi.y;
                let r2 = dx * dx + dy * dy + eps2;
                let r = r2.sqrt();
                let a = self.g * bj.mass / r2;
                ax += a * dx / r;
                ay += a * dy / r;
            }

            let next_x = 2.0 * bi.x - bi.prev_x + ax * dt2;
            let next_y = 2.0 * bi.y - bi.prev_y + ay * dt2;

            next_bodies[i].prev_x = bi.x;
            next_bodies[i].prev_y = bi.y;
            next_bodies[i].x = next_x;
            next_bodies[i].y = next_y;
        }

        NBodyState { bodies: next_bodies }
    }

    fn name(&self) -> &str {
        "nbody_gravity"
    }
}
