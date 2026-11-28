use plotters::prelude::*;

/// Izhikevich 神经元模型结构
#[derive(Clone)]
struct IzhikevichNeuron {
    a: f64,  // 恢复变量时间尺度
    b: f64,  // 恢复变量对电压的敏感度
    c: f64,  // 放电后电压重置值
    d: f64,  // 放电后恢复变量的增量
    i_ext: f64,  // 外部输入电流
}

impl IzhikevichNeuron {
    /// 创建 Regular Spiking (RS) 神经元
    fn regular_spiking(i_ext: f64) -> Self {
        Self {
            a: 0.02,
            b: 0.2,
            c: -65.0,
            d: 8.0,
            i_ext,
        }
    }

    /// 创建 Chattering 神经元
    fn chattering(i_ext: f64) -> Self {
        Self {
            a: 0.02,
            b: 0.2,
            c: -50.0,
            d: 2.0,
            i_ext,
        }
    }

    /// 创建 Fast Spiking (FS) 神经元
    fn fast_spiking(i_ext: f64) -> Self {
        Self {
            a: 0.1,
            b: 0.2,
            c: -65.0,
            d: 2.0,
            i_ext,
        }
    }

}

/// 模拟神经元并返回时间和电压数据（使用简单的前向欧拉方法）
fn simulate_neuron(
    neuron: &IzhikevichNeuron,
    duration: f64,
    dt: f64,
) -> (Vec<f64>, Vec<f64>) {
    let mut time_points = Vec::new();
    let mut voltage_points = Vec::new();

    // 初始状态：v = -65mV, u = b*v
    let mut v = -65.0;
    let mut u = neuron.b * v;
    let mut t = 0.0;

    // 记录初始状态
    time_points.push(t);
    voltage_points.push(v);

    // 使用前向欧拉方法逐步求解
    while t < duration {
        // Izhikevich 方程
        let dv = 0.04 * v * v + 5.0 * v + 140.0 - u + neuron.i_ext;
        let du = neuron.a * (neuron.b * v - u);

        // 更新状态
        v += dv * dt;
        u += du * dt;
        t += dt;

        // 检查是否放电
        if v >= 30.0 {
            v = neuron.c;
            u += neuron.d;
        }

        // 记录数据点
        time_points.push(t);
        voltage_points.push(v);
    }

    (time_points, voltage_points)
}

/// 绘制神经元放电图
fn plot_neuron_activity(
    time: &[f64],
    voltage: &[f64],
    filename: &str,
    title: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = BitMapBackend::new(filename, (1200, 600)).into_drawing_area();
    root.fill(&WHITE)?;

    let min_v = voltage.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_v = voltage.iter().cloned().fold(f64::NEG_INFINITY, f64::max);

    let mut chart = ChartBuilder::on(&root)
        .caption(title, ("sans-serif", 40).into_font())
        .margin(10)
        .x_label_area_size(40)
        .y_label_area_size(50)
        .build_cartesian_2d(0f64..time.last().unwrap_or(&200.0).clone(), min_v..max_v)?;

    chart
        .configure_mesh()
        .x_desc("时间 (ms)")
        .y_desc("膜电位 (mV)")
        .draw()?;

    chart.draw_series(LineSeries::new(
        time.iter().zip(voltage.iter()).map(|(t, v)| (*t, *v)),
        &BLUE,
    ))?;

    root.present()?;
    println!("图像已保存到: {}", filename);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Izhikevich 神经元模型模拟 ===\n");

    // 模拟参数
    let duration = 200.0;  // 模拟时长 (ms)
    let dt = 0.25;         // 时间步长 (ms) - 更小的步长提高精度
    let input_current = 10.0;  // 输入电流 (μA/cm²)

    // 1. Regular Spiking 神经元
    println!("正在模拟 Regular Spiking 神经元...");
    let rs_neuron = IzhikevichNeuron::regular_spiking(input_current);
    let (time_rs, voltage_rs) = simulate_neuron(&rs_neuron, duration, dt);
    plot_neuron_activity(
        &time_rs,
        &voltage_rs,
        "regular_spiking.png",
        "Regular Spiking 神经元放电模式",
    )?;

    // 2. Chattering 神经元
    println!("正在模拟 Chattering 神经元...");
    let chat_neuron = IzhikevichNeuron::chattering(input_current);
    let (time_chat, voltage_chat) = simulate_neuron(&chat_neuron, duration, dt);
    plot_neuron_activity(
        &time_chat,
        &voltage_chat,
        "chattering.png",
        "Chattering 神经元放电模式",
    )?;

    // 3. Fast Spiking 神经元
    println!("正在模拟 Fast Spiking 神经元...");
    let fs_neuron = IzhikevichNeuron::fast_spiking(input_current);
    let (time_fs, voltage_fs) = simulate_neuron(&fs_neuron, duration, dt);
    plot_neuron_activity(
        &time_fs,
        &voltage_fs,
        "fast_spiking.png",
        "Fast Spiking 神经元放电模式",
    )?;

    println!("\n✅ 所有神经元模拟完成！");
    println!("生成的图像：");
    println!("  - regular_spiking.png");
    println!("  - chattering.png");
    println!("  - fast_spiking.png");

    Ok(())
}
