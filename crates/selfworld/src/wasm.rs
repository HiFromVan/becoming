//! 网页版接口：把 lib.rs 里同一份实验代码编译成 WebAssembly（不依赖 wasm-bindgen）。
//!
//! 这里只加网页才需要的东西：撤销扰动、全部复原、计时（学会 / 恢复用了多少步）。
//! 小车怎么感知、怎么动、怎么学、身体模型怎么修正，全部直接调用 lib.rs，不另写一份。
//!
//!   cargo build -p selfworld --lib --release --target wasm32-unknown-unknown

use crate::*;
use std::sync::Mutex;

/// 水流强度：和 main.rs 的默认值相同（石堆 04 按预注册规则校准得到）。
const CURRENT: f64 = 0.1;
/// 每辆车状态在输出缓冲区里占多少个数；缓冲区开头是 HEAD 个常数。
const HEAD: usize = 8;
const STRIDE: usize = 32;

struct Track {
    t: usize,
    calm: usize,
    since: usize,
    result: f64, // -2 = 还没结果，-1 = 超时，>= 0 = 用了多少步
    recover: bool,
    jumps: usize,
}

struct Lab {
    cars: Vec<Car>,
    track: Vec<Track>,
    out: Vec<f64>,
}

static LAB: Mutex<Option<Lab>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Lab) -> R) -> Option<R> {
    LAB.lock().ok()?.as_mut().map(f)
}

fn restart_clock(lab: &mut Lab) {
    for t in lab.track.iter_mut() {
        t.since = t.t;
        t.calm = 0;
        t.result = -2.0;
        t.recover = true;
    }
}

/// 换一批小车：三组用同一个种子，初始参数、位置、食物完全相同（和正式实验的 run_seed 一样）。
#[unsafe(no_mangle)]
pub extern "C" fn sw_reset(seed: u32) {
    let cars: Vec<Car> = [Kind::R, Kind::S, Kind::S0].into_iter().map(|k| Car::new(k, seed as u64)).collect();
    let track = (0..3).map(|_| Track { t: 0, calm: 0, since: 0, result: -2.0, recover: false, jumps: 0 }).collect();
    *LAB.lock().unwrap() = Some(Lab { cars, track, out: vec![0.0; HEAD + 3 * STRIDE] });
}

/// 三辆车各走 n 步。稳定判定和 Car::settle 相同：能量连续 STABLE 步不低于 THETA。
#[unsafe(no_mangle)]
pub extern "C" fn sw_step(n: u32) {
    with(|lab| {
        for (car, tr) in lab.cars.iter_mut().zip(lab.track.iter_mut()) {
            for _ in 0..n {
                let q = car.q;
                car.step();
                if car.q != q {
                    tr.jumps += 1;
                }
                tr.t += 1;
                tr.calm = if car.energy >= THETA { tr.calm + 1 } else { 0 };
                if tr.result == -2.0 {
                    if tr.calm >= STABLE {
                        tr.result = (tr.t - tr.since - STABLE) as f64;
                    } else if tr.t - tr.since >= CAP + STABLE {
                        tr.result = -1.0;
                    }
                }
            }
        }
    });
}

/// 扰动 k（顺序同 PERTURB）。on = 1 施加（直接调用 Car::perturb）；on = 0 撤销前三种。
#[unsafe(no_mangle)]
pub extern "C" fn sw_perturb(k: u32, on: u32) {
    with(|lab| {
        for car in lab.cars.iter_mut() {
            match (k, on) {
                (0, 0) => car.swap = false,
                (1, 0) => car.reverse_right = false,
                (2, 0) => car.current = 0.0,
                (_, 0) => {}
                _ => car.perturb(k as usize, CURRENT),
            }
        }
        restart_clock(lab);
    });
}

/// 全部复原：身体和水流恢复正常，食物恢复成 FOOD_N 块、随机分布。
#[unsafe(no_mangle)]
pub extern "C" fn sw_heal() {
    with(|lab| {
        for car in lab.cars.iter_mut() {
            car.swap = false;
            car.reverse_right = false;
            car.current = 0.0;
            if car.patch.take().is_some() {
                car.food = (0..FOOD_N).map(|_| car.spot()).collect();
            }
        }
        restart_clock(lab);
    });
}

/// 把当前状态写进缓冲区，返回它在 WebAssembly 内存里的地址（f64 数组）。
/// 开头：SIZE, EAT_R, THETA, STABLE, CAP, HEAD, STRIDE, 车数；之后每辆车 STRIDE 个数，见下。
#[unsafe(no_mangle)]
pub extern "C" fn sw_state() -> *const f64 {
    with(|lab| {
        let o = &mut lab.out;
        o[..HEAD].copy_from_slice(&[SIZE, EAT_R, THETA, STABLE as f64, CAP as f64, HEAD as f64, STRIDE as f64, 3.0]);
        for (i, (c, t)) in lab.cars.iter().zip(&lab.track).enumerate() {
            let b = &mut o[HEAD + i * STRIDE..HEAD + (i + 1) * STRIDE];
            b.fill(0.0);
            let (px, py, pon) = c.patch.map_or((0.0, 0.0, 0.0), |(x, y)| (x, y, 1.0));
            let head = [
                c.x, c.y, c.h, c.energy, // 0-3
                t.t as f64, t.calm as f64, t.since as f64, t.result, t.recover as u8 as f64, t.jumps as f64, // 4-9
                c.q[0], c.q[1], c.q[2], // 10-12
                c.a[0][0], c.a[0][1], c.a[1][0], c.a[1][1], c.c, // 13-17
                c.current, c.swap as u8 as f64, c.reverse_right as u8 as f64, pon, px, py, // 18-23
                c.food.len() as f64, // 24
            ];
            b[..head.len()].copy_from_slice(&head);
            for (j, &(fx, fy)) in c.food.iter().take(3).enumerate() {
                b[25 + 2 * j] = fx; // 25-30
                b[26 + 2 * j] = fy;
            }
        }
        o.as_ptr()
    })
    .unwrap_or(std::ptr::null())
}
