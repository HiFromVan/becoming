use macroquad::prelude::*;
use physics::{Gravity, ParticleState};
use core::rule::Rule;

const G: f32 = 1.0;
const MASS: f32 = 1000.0;
const DT: f32 = 0.1;
const TRAIL_LEN: usize = 800;

#[macroquad::main("引力")]
async fn main() {
    let rule = Gravity::new(G, MASS);

    let mut state = make_particle(100.0, 0.0, 0.0, 3.0);
    let mut trail: Vec<(f32, f32)> = Vec::with_capacity(TRAIL_LEN);

    let bg = Color::from_hex(0x0a0a0f);
    let particle_color = Color::new(0.8, 0.95, 1.0, 1.0);
    let center_color = Color::new(1.0, 0.8, 0.3, 1.0);
    let ui_color = Color::new(1.0, 1.0, 1.0, 0.3);

    let mut paused = false;
    let mut step_count: u64 = 0;

    loop {
        if is_key_pressed(KeyCode::Space) { paused = !paused; }
        if is_key_pressed(KeyCode::R) {
            state = make_particle(100.0, 0.0, 0.0, 3.0);
            trail.clear();
            step_count = 0;
        }

        if !paused {
            trail.push((state.x, state.y));
            if trail.len() > TRAIL_LEN { trail.remove(0); }
            state = rule.step(&state, DT);
            step_count += 1;
        }

        clear_background(bg);

        let sw = screen_width();
        let sh = screen_height();
        let cx = sw / 2.0;
        let cy = sh / 2.0;
        let scale = 2.5_f32;

        // 轨迹
        for (i, &(x, y)) in trail.iter().enumerate() {
            let alpha = i as f32 / trail.len() as f32;
            let color = Color::new(0.3, 0.6, 1.0, alpha * 0.6);
            draw_circle(cx + x * scale, cy + y * scale, 1.2, color);
        }

        // 质量中心
        draw_circle(cx, cy, 8.0, center_color);
        draw_circle(cx, cy, 4.0, WHITE);

        // 粒子
        draw_circle(cx + state.x * scale, cy + state.y * scale, 5.0, particle_color);

        // 速度向量
        let speed = (state.vx * state.vx + state.vy * state.vy).sqrt();
        let vscale = 4.0;
        draw_line(
            cx + state.x * scale,
            cy + state.y * scale,
            cx + state.x * scale + state.vx * vscale,
            cy + state.y * scale + state.vy * vscale,
            1.5,
            Color::new(1.0, 0.5, 0.3, 0.7),
        );

        // UI
        draw_text(&format!("step: {}   speed: {:.2}", step_count, speed), 16.0, sh - 20.0, 18.0, ui_color);
        draw_text("Space: pause/resume   R: reset", 16.0, sh - 4.0, 14.0, ui_color);

        next_frame().await;
    }
}

fn make_particle(x: f32, y: f32, vx: f32, vy: f32) -> ParticleState {
    let dt = DT;
    ParticleState { x, y, vx, vy, prev_x: x - vx * dt, prev_y: y - vy * dt }
}
