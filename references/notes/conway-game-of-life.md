# Conway's Game of Life

John Conway, 1970.

三条规则，运行在一个无限的二维网格上。每个格子只有两种状态：活，或死。

---

## 规则

每一步，对每个格子检查它的八个邻居：

1. 活细胞，邻居 < 2 → 死（孤独）
2. 活细胞，邻居 2 或 3 → 活（稳定）
3. 活细胞，邻居 > 3 → 死（拥挤）
4. 死细胞，邻居 = 3 → 活（繁殖）

没有别的规则。没有目标。没有设计者。

---

## 为什么它重要

Conway 不是想模拟生命。他想找到最简单的规则集，让"计算"能够自发涌现。

结果他得到的远不止于此——

- **静物**（Still lifes）：稳定不变的结构
- **振荡器**（Oscillators）：周期性重复的结构
- **滑翔机**（Gliders）：在网格上移动的结构
- **滑翔机枪**（Glider guns）：持续产生滑翔机的结构
- **图灵完备性**：整个系统可以模拟任意计算

没有人设计滑翔机。它从规则里长出来。

这是涌现（emergence）最干净的例子之一：
整体的行为，无法从单个部件的规则里预测。

---

## Rust 实现

```rust
use std::collections::HashSet;

type Cell = (i64, i64);

fn neighbors(cell: Cell) -> [Cell; 8] {
    let (x, y) = cell;
    [
        (x-1, y-1), (x, y-1), (x+1, y-1),
        (x-1, y  ),            (x+1, y  ),
        (x-1, y+1), (x, y+1), (x+1, y+1),
    ]
}

fn step(alive: &HashSet<Cell>) -> HashSet<Cell> {
    // 收集所有需要检查的格子（活细胞 + 它们的邻居）
    let mut candidate_counts: std::collections::HashMap<Cell, u8> =
        std::collections::HashMap::new();

    for &cell in alive {
        candidate_counts.entry(cell).or_insert(0);
        for neighbor in neighbors(cell) {
            *candidate_counts.entry(neighbor).or_insert(0) += 1;
        }
    }

    candidate_counts
        .into_iter()
        .filter(|&(cell, count)| {
            count == 3 || (count == 2 && alive.contains(&cell))
        })
        .map(|(cell, _)| cell)
        .collect()
}

fn print_grid(alive: &HashSet<Cell>, x_range: std::ops::Range<i64>, y_range: std::ops::Range<i64>) {
    for y in y_range.clone() {
        for x in x_range.clone() {
            print!("{}", if alive.contains(&(x, y)) { "█ " } else { "· " });
        }
        println!();
    }
}

fn main() {
    // 滑翔机（Glider）— 最简单的移动结构
    let mut alive: HashSet<Cell> = [
        (1, 0),
        (2, 1),
        (0, 2), (1, 2), (2, 2),
    ].into();

    for generation in 0..20 {
        println!("Generation {}", generation);
        print_grid(&alive, -1..6, -1..6);
        println!();
        alive = step(&alive);
    }
}
```

运行：把这段代码放进任意 Rust 项目的 `main.rs`，`cargo run`。

---

## 和 Becoming 的关系

Conway 的世界是离散的——格子，整数坐标，开/关状态。
它的规则是局部的——每个格子只看自己的八个邻居。
它的时间是同步的——所有格子同时更新。

这三个选择都是可以质疑的。

Lenia 把离散变成了连续。
Becoming 可以质疑任何一个。

Conway 是起点，不是答案。
他证明了涌现是可能的。
他没有告诉我们涌现是什么。
