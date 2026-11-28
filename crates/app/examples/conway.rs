use macroquad::prelude::*;
use std::collections::HashSet;

type Cell = (i64, i64);

fn neighbors((x, y): Cell) -> [Cell; 8] {
    [(x-1,y-1),(x,y-1),(x+1,y-1),(x-1,y),(x+1,y),(x-1,y+1),(x,y+1),(x+1,y+1)]
}

fn step(alive: &HashSet<Cell>) -> HashSet<Cell> {
    let mut counts: std::collections::HashMap<Cell, u8> = std::collections::HashMap::new();
    for &cell in alive {
        counts.entry(cell).or_insert(0);
        for n in neighbors(cell) {
            *counts.entry(n).or_insert(0) += 1;
        }
    }
    counts.into_iter()
        .filter(|&(cell, count)| count == 3 || (count == 2 && alive.contains(&cell)))
        .map(|(cell, _)| cell)
        .collect()
}

fn gosper_glider_gun() -> HashSet<Cell> {
    [
        (1,5),(1,6),(2,5),(2,6),
        (11,5),(11,6),(11,7),(12,4),(12,8),(13,3),(13,9),(14,3),(14,9),
        (15,6),(16,4),(16,8),(17,5),(17,6),(17,7),(18,6),
        (21,3),(21,4),(21,5),(22,3),(22,4),(22,5),(23,2),(23,6),
        (25,1),(25,2),(25,6),(25,7),
        (35,3),(35,4),(36,3),(36,4),
    ].into()
}

#[macroquad::main("Conway's Game of Life")]
async fn main() {
    let cell_size = 14.0_f32;
    let bg = Color::from_hex(0x0d0d0d);
    let fg = Color::from_hex(0xe8e8e8);
    let grid_color = Color::new(1.0, 1.0, 1.0, 0.04);
    let ui_color = Color::new(1.0, 1.0, 1.0, 0.35);

    let mut alive = gosper_glider_gun();
    let mut generation: usize = 0;
    let mut paused = false;
    let mut step_timer = 0.0_f32;
    let speed = 0.08; // seconds per generation

    // 视口偏移（拖拽用）
    let mut offset = Vec2::new(2.0, 2.0);
    let mut drag_start: Option<(Vec2, Vec2)> = None;

    loop {
        let dt = get_frame_time();
        let sw = screen_width();
        let sh = screen_height();

        // 输入
        if is_key_pressed(KeyCode::Space) { paused = !paused; }
        if is_key_pressed(KeyCode::R) { alive = gosper_glider_gun(); generation = 0; }

        // 鼠标拖拽平移
        if is_mouse_button_pressed(MouseButton::Left) {
            drag_start = Some((mouse_position().into(), offset));
        }
        if is_mouse_button_released(MouseButton::Left) { drag_start = None; }
        if let Some((start, base)) = drag_start {
            let pos: Vec2 = mouse_position().into();
            offset = base + (pos - start) / cell_size;
        }

        // 滚轮缩放（简单版：暂不实现，留给后续）

        // 更新
        if !paused {
            step_timer += dt;
            if step_timer >= speed {
                step_timer = 0.0;
                alive = step(&alive);
                generation += 1;
            }
        }

        // 渲染
        clear_background(bg);

        // 网格线
        let cols = (sw / cell_size) as i64 + 2;
        let rows = (sh / cell_size) as i64 + 2;
        for col in 0..cols {
            let x = col as f32 * cell_size;
            draw_line(x, 0.0, x, sh, 0.5, grid_color);
        }
        for row in 0..rows {
            let y = row as f32 * cell_size;
            draw_line(0.0, y, sw, y, 0.5, grid_color);
        }

        // 活细胞
        for &(cx, cy) in &alive {
            let sx = (cx as f32 + offset.x) * cell_size;
            let sy = (cy as f32 + offset.y) * cell_size;
            if sx > -cell_size && sx < sw && sy > -cell_size && sy < sh {
                let pad = 1.5;
                draw_rectangle(sx + pad, sy + pad, cell_size - pad*2.0, cell_size - pad*2.0, fg);
            }
        }

        // UI
        let status = if paused { "PAUSED" } else { "RUNNING" };
        draw_text(&format!("Generation: {}   Cells: {}   {}", generation, alive.len(), status), 16.0, sh - 20.0, 18.0, ui_color);
        draw_text("Space: pause/resume   R: reset   drag: pan", 16.0, sh - 4.0, 14.0, ui_color);

        next_frame().await;
    }
}
