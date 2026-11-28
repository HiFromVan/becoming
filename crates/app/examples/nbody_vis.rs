use macroquad::prelude::*;
use physics::{NBodyGravity, NBodyState, Body};
use core::rule::Rule;

const G: f32 = 1.0;
const SOFTENING: f32 = 5.0;
const DT: f32 = 0.1;
const TRAIL_LEN: usize = 80;
const DEFAULT_N: usize = 30;
const SPAWN_RADIUS: f32 = 150.0;
// 切向速度约为圆轨道速度的 70%，低于逃逸速度，系统会收缩聚集
const ANGULAR_MOMENTUM: f32 = 0.28;

#[macroquad::main("N 体引力")]
async fn main() {
    let rule = NBodyGravity::new(G, SOFTENING);
    let mut n = DEFAULT_N;
    let mut state = make_system(n);
    let mut trails: Vec<Vec<(f32, f32)>> = vec![Vec::new(); n];

    let bg = Color::from_hex(0x07070f);
    let ui_color = Color::new(1.0, 1.0, 1.0, 0.35);
    let mut paused = false;
    let mut step_count: u64 = 0;

    loop {
        if is_key_pressed(KeyCode::Space) { paused = !paused; }
        if is_key_pressed(KeyCode::R) {
            state = make_system(n);
            trails = vec![Vec::new(); n];
            step_count = 0;
        }
        if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
            n = (n + 5).min(100);
            state = make_system(n);
            trails = vec![Vec::new(); n];
            step_count = 0;
        }
        if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
            n = (n as isize - 5).max(5) as usize;
            state = make_system(n);
            trails = vec![Vec::new(); n];
            step_count = 0;
        }

        if !paused {
            for (i, body) in state.bodies.iter().enumerate() {
                trails[i].push((body.x, body.y));
                if trails[i].len() > TRAIL_LEN { trails[i].remove(0); }
            }
            state = rule.step(&state, DT);
            step_count += 1;
        }

        clear_background(bg);

        let sw = screen_width();
        let sh = screen_height();
        let cx = sw / 2.0;
        let cy = sh / 2.0;
        let scale = 1.8_f32;

        // 轨迹
        for (i, trail) in trails.iter().enumerate() {
            let hue = (i as f32 / n as f32) * 360.0;
            for (j, &(x, y)) in trail.iter().enumerate() {
                let alpha = (j as f32 / trail.len() as f32) * 0.4;
                let c = hsv_to_rgb(hue, 0.6, 0.9, alpha);
                draw_circle(cx + x * scale, cy + y * scale, 1.0, c);
            }
        }

        // 粒子
        for (i, body) in state.bodies.iter().enumerate() {
            let speed = body.speed(DT);
            let max_speed = 8.0_f32;
            let t = (speed / max_speed).clamp(0.0, 1.0);
            // 慢=蓝，快=红
            let color = Color::new(t, 0.3 * (1.0 - t), 1.0 - t, 1.0);
            let radius = (body.mass.sqrt() * 2.5).clamp(2.5, 8.0);
            let hue = (i as f32 / n as f32) * 360.0;
            let glow = hsv_to_rgb(hue, 0.5, 1.0, 0.15);
            draw_circle(cx + body.x * scale, cy + body.y * scale, radius * 2.2, glow);
            draw_circle(cx + body.x * scale, cy + body.y * scale, radius, color);
        }

        // UI
        draw_text(&format!("N={n}  step={step_count}"), 16.0, sh - 20.0, 18.0, ui_color);
        draw_text("Space: pause   R: reset   +/-: 粒子数", 16.0, sh - 4.0, 14.0, ui_color);

        next_frame().await;
    }
}

fn make_system(n: usize) -> NBodyState {
    use std::f32::consts::TAU;
    let mut bodies = Vec::with_capacity(n);
    // 用固定种子风格：用 n 和 index 生成伪随机，避免依赖 rand crate
    for i in 0..n {
        let angle = (i as f32 * 2.399963) % TAU; // 黄金角分布
        let r = SPAWN_RADIUS * ((i as f32 + 1.0) / n as f32).sqrt();
        let x = r * angle.cos();
        let y = r * angle.sin();
        // 切向速度，给整体角动量
        let vx = -ANGULAR_MOMENTUM * y / r;
        let vy =  ANGULAR_MOMENTUM * x / r;
        bodies.push(Body::new(x, y, vx, vy, 1.0, DT));
    }
    NBodyState { bodies }
}

fn hsv_to_rgb(h: f32, s: f32, v: f32, a: f32) -> Color {
    let h = h % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 { (c, x, 0.0) }
        else if h < 120.0 { (x, c, 0.0) }
        else if h < 180.0 { (0.0, c, x) }
        else if h < 240.0 { (0.0, x, c) }
        else if h < 300.0 { (x, 0.0, c) }
        else { (c, 0.0, x) };
    Color::new(r + m, g + m, b + m, a)
}
