// 背景：几千个粒子随页面滚动变换形态。
// 混沌 → 星系 → 细胞 → 神经网络 → 夜晚的地球 → 睁开的眼睛 → 石堆
// 页面上带 data-stage 的区块经过屏幕中间时，切换到对应形态。
(() => {
  const cv = document.getElementById('bg');
  if (!cv) return;
  const ctx = cv.getContext('2d');
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const small = matchMedia('(max-width: 700px)').matches;
  const N = reduce ? 900 : small ? 1500 : 3000;

  let seed = 20261205;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const gauss = () => Math.sqrt(-2 * Math.log(rnd() || 1e-9)) * Math.cos(6.2832 * rnd());
  const TAU = Math.PI * 2;

  // 每个粒子的当前状态
  const px = new Float32Array(N), py = new Float32Array(N), pz = new Float32Array(N);
  const vx = new Float32Array(N), vy = new Float32Array(N), vz = new Float32Array(N);
  const cr = new Float32Array(N), cg = new Float32Array(N), cb = new Float32Array(N), br = new Float32Array(N);
  const kk = new Float32Array(N), ph = new Float32Array(N), w = new Float32Array(N);
  // 目标（每帧由当前形态算出）
  const tx = new Float32Array(N), ty = new Float32Array(N), tz = new Float32Array(N);
  const tr = new Float32Array(N), tg = new Float32Array(N), tb = new Float32Array(N), tbr = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    kk[i] = 0.012 + rnd() * 0.03; ph[i] = rnd() * TAU; w[i] = 0.4 + rnd() * 1.4;
    // 开场：所有粒子挤在一点，然后炸开
    const a = rnd() * TAU, b = Math.acos(2 * rnd() - 1), s = 0.04 + rnd() * 0.12;
    vx[i] = Math.sin(b) * Math.cos(a) * s; vy[i] = Math.sin(b) * Math.sin(a) * s; vz[i] = Math.cos(b) * s;
    cr[i] = 255; cg[i] = 240; cb[i] = 220; br[i] = 1;
  }
  const set = (i, x, y, z, r, g, b, bright) => { tx[i] = x; ty[i] = y; tz[i] = z; tr[i] = r; tg[i] = g; tb[i] = b; tbr[i] = bright; };
  const onSphere = () => { const a = rnd() * TAU, z = 2 * rnd() - 1, s = Math.sqrt(1 - z * z); return [s * Math.cos(a), z, s * Math.sin(a)]; };
  const inSphere = () => { const p = onSphere(), r = Math.cbrt(rnd()); return [p[0] * r, p[1] * r, p[2] * r]; };

  // ---------- 各种形态的静态数据（只算一次） ----------
  // 混沌
  const chaos = Array.from({ length: N }, () => inSphere().map(v => v * 1.7));

  // 星系：两条对数螺旋臂 + 核球
  const galaxy = Array.from({ length: N }, (_, i) => {
    if (i < N * 0.18) { const p = inSphere(); return { x: p[0] * 0.2, y: p[1] * 0.12, z: p[2] * 0.2, core: 1 }; }
    const r = 0.12 + Math.pow(rnd(), 0.75) * 1.25, arm = (i % 2) * Math.PI;
    const ang = arm + Math.log(r) * 2.4 + gauss() * 0.32 / (r + 0.4);
    return { r, ang, y: gauss() * 0.03, core: 0, pink: rnd() < 0.05 };
  });

  // 细胞：膜 + 细胞核 + 细胞质
  const cell = Array.from({ length: N }, (_, i) => {
    const f = i / N;
    if (f < 0.55) { const p = onSphere(); return { t: 0, p }; }
    if (f < 0.72) { const p = rnd() < 0.6 ? onSphere() : inSphere(); return { t: 1, p }; }
    return { t: 2, p: inSphere() };
  });

  // 神经网络：节点 + 连线上的粒子，电脉冲沿线跑
  const NODES = 38;
  const nodes = Array.from({ length: NODES }, () => { const p = inSphere(); return [p[0] * 1.5, p[1] * 0.85, p[2] * 0.9]; });
  const edges = [];
  nodes.forEach((a, i) => {
    nodes.map((b, j) => [j, (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2]).sort((x, y) => x[1] - y[1]).slice(1, 4)
      .forEach(([j]) => { if (!edges.some(e => (e.a === i && e.b === j) || (e.a === j && e.b === i))) edges.push({ a: i, b: j, s: 0.15 + rnd() * 0.35, o: rnd(), bend: [gauss() * 0.12, gauss() * 0.12, gauss() * 0.12] }); });
  });
  const neuro = Array.from({ length: N }, (_, i) => {
    if (i < N * 0.16) return { node: i % NODES, off: [gauss() * 0.035, gauss() * 0.035, gauss() * 0.035] };
    return { edge: (rnd() * edges.length) | 0, u: rnd() };
  });

  // 夜晚的地球：陆地上的城市灯光 + 海洋 + 城市之间的光弧
  const landNoise = (lat, lon) => Math.sin(3 * lon) * Math.cos(2 * lat) + 0.5 * Math.sin(5 * lon + 1.3) * Math.sin(4 * lat + 0.7) + 0.3 * Math.sin(9 * lon + 2) * Math.cos(7 * lat);
  const toXYZ = (lat, lon, r) => [r * Math.cos(lat) * Math.cos(lon), r * Math.sin(lat), r * Math.cos(lat) * Math.sin(lon)];
  const cities = [];
  while (cities.length < 70) {
    const lat = Math.asin(2 * rnd() - 1) * 0.85, lon = rnd() * TAU;
    if (landNoise(lat, lon) > 0.35) cities.push([lat, lon]);
  }
  const globe = Array.from({ length: N }, (_, i) => {
    const f = i / N;
    if (f < 0.72) {
      for (;;) {
        const lat = Math.asin(2 * rnd() - 1), lon = rnd() * TAU, land = landNoise(lat, lon) > 0.25;
        if (!land && rnd() > 0.35) continue;
        let near = 0;
        for (const [a, b] of cities) { const d = (lat - a) ** 2 + ((lon - b + 9.42) % TAU - 3.14) ** 2; if (d < 0.02) near = Math.max(near, 1 - d / 0.02); }
        return { p: toXYZ(lat, lon, 0.85), land, near };
      }
    }
    const c1 = cities[(rnd() * cities.length) | 0], c2 = cities[(rnd() * cities.length) | 0];
    return { arc: [toXYZ(c1[0], c1[1], 1), toXYZ(c2[0], c2[1], 1)], u: rnd(), s: 0.1 + rnd() * 0.2 };
  });

  // 眼睛：眼眶 + 虹膜纤维 + 瞳孔边 + 向外发散的光线
  const eye = Array.from({ length: N }, (_, i) => {
    const f = i / N;
    if (f < 0.26) return { t: 0, x: rnd() * 2 - 1, up: rnd() < 0.5 };
    if (f < 0.66) return { t: 1, a: (((rnd() * 96) | 0) / 96) * TAU + gauss() * 0.01, r: 0.16 + Math.pow(rnd(), 0.8) * 0.22 };
    if (f < 0.74) return { t: 2, a: rnd() * TAU };
    return { t: 3, a: rnd() * TAU, u: rnd() };
  });

  // 石堆：五块扁石头往上垒
  const STONES = [[0.78, 0.2, 0.62], [0.62, 0.19, 0.5], [0.48, 0.17, 0.4], [0.35, 0.14, 0.3], [0.23, 0.11, 0.2]];
  const stoneY = []; { let y = -0.75; for (const s of STONES) { y += s[1]; stoneY.push(y); y += s[1] * 0.85; } }
  const areas = STONES.map(s => s[0] * s[2]), areaSum = areas.reduce((a, b) => a + b);
  const cairn = Array.from({ length: N }, (_, i) => {
    if (i < N * 0.1) { const a = rnd() * TAU, r = 0.9 + rnd() * 0.9; return { ground: 1, p: [Math.cos(a) * r, -0.75, Math.sin(a) * r * 0.6] }; }
    let x = rnd() * areaSum, k = 0; while (x > areas[k]) { x -= areas[k]; k++; }
    const p = onSphere(), rough = 1 + 0.06 * Math.sin(p[0] * 7 + k) * Math.cos(p[2] * 5);
    return { k, p: [p[0] * STONES[k][0] * rough, p[1] * STONES[k][1] * rough + stoneY[k], p[2] * STONES[k][2] * rough], tone: rnd() };
  });

  // ---------- 每帧算目标 ----------
  const mouse = { x: 0, y: 0, sx: 0, sy: 0 };
  const STAGES = {
    chaos: { spin: 0.03, pitch: 0.2, scale: 1, fn(t) {
      for (let i = 0; i < N; i++) {
        const c = chaos[i], j = 0.07;
        const tw = 0.25 + 0.75 * (0.5 + 0.5 * Math.sin(t * w[i] * 2 + ph[i]));
        set(i, c[0] + Math.sin(t * w[i] * 0.5 + ph[i]) * j, c[1] + Math.cos(t * w[i] * 0.4 + ph[i]) * j, c[2] + Math.sin(t * w[i] * 0.3 + ph[i] * 2) * j, 190, 205, 255, tw * 0.75);
      }
    } },
    galaxy: { spin: 0.04, pitch: 1.05, scale: 1.05, fn(t) {
      for (let i = 0; i < N; i++) {
        const g = galaxy[i];
        if (g.core) { set(i, g.x, g.y, g.z, 255, 214, 160, 0.9); continue; }
        const a = g.ang + t * 0.05;
        if (g.pink) set(i, g.r * Math.cos(a), g.y, g.r * Math.sin(a), 255, 120, 170, 0.9);
        else set(i, g.r * Math.cos(a), g.y, g.r * Math.sin(a), 175 + 60 * (1 - g.r), 195, 255, 0.35 + 0.5 * (1 - g.r / 1.4));
      }
    } },
    cell: { spin: 0.08, pitch: 0.3, scale: 1, fn(t) {
      for (let i = 0; i < N; i++) {
        const c = cell[i], [x, y, z] = c.p;
        if (c.t === 0) {
          const th = Math.atan2(z, x), r = 0.78 * (1 + 0.05 * Math.sin(3 * th + t * 1.4) + 0.035 * Math.sin(5 * y * 3 - t * 1.1));
          set(i, x * r, y * r, z * r, 120, 255, 195, 0.55);
        } else if (c.t === 1) {
          const r = 0.24 * (1 + 0.04 * Math.sin(t * 2 + ph[i]));
          set(i, x * r + 0.12, y * r + 0.05, z * r, 255, 190, 120, 0.8);
        } else {
          const j = 0.05;
          set(i, x * 0.7 + Math.sin(t * w[i] + ph[i]) * j, y * 0.7 + Math.cos(t * w[i] * 0.8 + ph[i]) * j, z * 0.7 + Math.sin(t * w[i] * 0.6 + ph[i] * 3) * j, 80, 190, 170, 0.3);
        }
      }
    } },
    neuro: { spin: 0.05, pitch: 0.25, scale: 1, fn(t) {
      for (let i = 0; i < N; i++) {
        const n = neuro[i];
        if (n.node !== undefined) {
          const p = nodes[n.node], pulse = 0.5 + 0.5 * Math.sin(t * 2.2 + n.node * 1.7);
          set(i, p[0] + n.off[0], p[1] + n.off[1], p[2] + n.off[2], 160, 235, 255, 0.5 + 0.6 * pulse);
          continue;
        }
        const e = edges[n.edge], a = nodes[e.a], b = nodes[e.b], u = n.u, m = 4 * u * (1 - u);
        let d = (u - (t * e.s + e.o)) % 1; if (d < 0) d += 1; d = Math.min(d, 1 - d);
        const spike = Math.exp(-((d / 0.035) ** 2));
        set(i, a[0] + (b[0] - a[0]) * u + e.bend[0] * m, a[1] + (b[1] - a[1]) * u + e.bend[1] * m, a[2] + (b[2] - a[2]) * u + e.bend[2] * m,
          100 + 155 * spike, 200 + 55 * spike, 255, 0.16 + 1.3 * spike);
      }
    } },
    globe: { spin: 0.12, pitch: 0.38, scale: 1, fn(t) {
      for (let i = 0; i < N; i++) {
        const g = globe[i];
        if (g.p) {
          const [x, y, z] = g.p;
          if (g.land) set(i, x, y, z, 255, 185 + 30 * g.near, 90 + 60 * g.near, 0.3 + 0.9 * g.near);
          else set(i, x, y, z, 50, 85, 160, 0.16);
          continue;
        }
        const [a, b] = g.arc, u = g.u;
        let x = a[0] + (b[0] - a[0]) * u, y = a[1] + (b[1] - a[1]) * u, z = a[2] + (b[2] - a[2]) * u;
        const len = Math.hypot(x, y, z) || 1, lift = 0.85 + 0.28 * Math.sin(Math.PI * u);
        let d = (u - t * g.s) % 1; if (d < 0) d += 1; d = Math.min(d, 1 - d);
        const glow = Math.exp(-((d / 0.06) ** 2));
        set(i, x / len * lift, y / len * lift, z / len * lift, 120 + 135 * glow, 215, 255, 0.1 + 0.9 * glow);
      }
    } },
    eye: { spin: 0, pitch: 0, scale: 1.05, flat: true, fn(t) {
      // 每 6 秒眨一次眼
      const bt = t % 6, open = bt < 0.25 ? Math.abs(Math.cos(bt / 0.25 * Math.PI)) * 0.95 + 0.05 : 1;
      const gx = mouse.sx * 0.28, gy = -mouse.sy * 0.14;
      const lidUp = x => 0.52 * Math.pow(Math.max(0, 1 - x * x), 0.85) * open, lidDn = x => -0.42 * Math.pow(Math.max(0, 1 - x * x), 0.85) * open;
      for (let i = 0; i < N; i++) {
        const e = eye[i];
        if (e.t === 0) {
          const X = e.x * 1.25, Y = e.up ? lidUp(e.x) : lidDn(e.x);
          set(i, X, Y + gauss() * 0.004, 0, 210, 240, 255, 0.75);
        } else if (e.t === 1 || e.t === 2) {
          const r = e.t === 2 ? 0.155 : e.r * (1 + 0.03 * Math.sin(t * 1.5 + e.a * 3));
          const X = gx + Math.cos(e.a) * r, Y = gy + Math.sin(e.a) * r;
          const inside = Y < lidUp(X / 1.25) && Y > lidDn(X / 1.25);
          const k = (r - 0.16) / 0.22; // 靠瞳孔金色，往外青色
          if (e.t === 2) set(i, X, Y, 0, 255, 255, 255, inside ? 0.9 : 0);
          else set(i, X, Y, 0, 255 - 165 * k, 200 + 20 * k, 120 + 135 * k, inside ? 0.85 : 0);
        } else {
          const r = 1.35 + ((e.u + t * 0.12) % 1) * 1.3;
          set(i, Math.cos(e.a) * r * 1.1, Math.sin(e.a) * r * 0.75, 0, 130, 180, 255, 0.5 * (1 - (r - 1.35) / 1.3));
        }
      }
    } },
    cairn: { spin: 0.1, pitch: 0.28, scale: 1.05, fn(t) {
      for (let i = 0; i < N; i++) {
        const c = cairn[i];
        if (c.ground) { set(i, c.p[0], c.p[1], c.p[2], 140, 130, 120, 0.25); continue; }
        if (c.k === STONES.length - 1) set(i, c.p[0], c.p[1], c.p[2], 255, 200, 120, 0.7 + 0.3 * Math.sin(t * 2 + ph[i]));
        else set(i, c.p[0], c.p[1], c.p[2], 200 + 30 * c.tone, 188 + 25 * c.tone, 170 + 20 * c.tone, 0.45);
      }
    } },
  };

  let stage = 'chaos', dim = 1, dimTarget = 1, cx = 0.5, cxTarget = 0.5, cy = 0.5, cyTarget = 0.5, shrink = 1, shrinkTarget = 1, yaw = 0, pitch = 0.2;
  const sections = [...document.querySelectorAll('[data-stage]')];
  function pickStage() {
    const mid = innerHeight * 0.55;
    for (const s of sections) {
      const r = s.getBoundingClientRect();
      if (r.top <= mid && r.bottom >= mid) {
        stage = s.dataset.stage in STAGES ? s.dataset.stage : 'chaos';
        dimTarget = s.dataset.dim ? +s.dataset.dim : 1;
        const side = s.dataset.side === 'right';
        cxTarget = innerWidth > 960 && side ? 0.66 : 0.5;
        // 手机竖屏：图形放上半屏，文字卡片在下半屏
        cyTarget = innerWidth <= 960 && side ? 0.28 : 0.5;
        shrinkTarget = innerWidth <= 960 && side ? 0.78 : 1;
        return;
      }
    }
  }
  addEventListener('scroll', pickStage, { passive: true });

  let W, H, dpr;
  function resize() {
    dpr = Math.min(devicePixelRatio || 1, 2);
    W = innerWidth; H = innerHeight;
    cv.width = W * dpr; cv.height = H * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = '#04050a'; ctx.fillRect(0, 0, W, H);
    pickStage();
  }
  addEventListener('resize', resize);
  addEventListener('pointermove', e => { mouse.x = e.clientX / innerWidth * 2 - 1; mouse.y = e.clientY / innerHeight * 2 - 1; });

  let t0 = performance.now(), running = true;
  document.addEventListener('visibilitychange', () => { running = !document.hidden; if (running) { t0 = performance.now() - tNow * 1000; requestAnimationFrame(frame); } });
  let tNow = 0;
  function frame(now) {
    if (!running) return;
    tNow = (now - t0) / 1000;
    const t = reduce ? tNow * 0.3 : tNow;
    const S = STAGES[stage];
    S.fn(t);
    mouse.sx += (mouse.x - mouse.sx) * 0.05; mouse.sy += (mouse.y - mouse.sy) * 0.05;
    dim += (dimTarget - dim) * 0.04; cx += (cxTarget - cx) * 0.04; cy += (cyTarget - cy) * 0.04; shrink += (shrinkTarget - shrink) * 0.04;
    yaw += S.spin * 0.016; pitch += (S.pitch - pitch) * 0.03;
    const ry = S.flat ? mouse.sx * 0.15 : yaw + mouse.sx * 0.35, rx = S.flat ? mouse.sy * 0.1 : pitch + mouse.sy * 0.15;
    const cyw = Math.cos(ry), syw = Math.sin(ry), cp = Math.cos(rx), sp = Math.sin(rx);
    const scale = Math.min(W, H) * 0.36 * S.scale * shrink, ox = W * cx, oy = H * cy;

    ctx.globalCompositeOperation = 'source-over';
    ctx.fillStyle = 'rgba(4,5,10,0.28)'; ctx.fillRect(0, 0, W, H);
    ctx.globalCompositeOperation = 'lighter';
    const intro = Math.min(1, tNow / 2.5); // 开场先让爆炸飞一会儿
    for (let i = 0; i < N; i++) {
      // 弹簧拉向目标
      const k = kk[i] * intro;
      vx[i] += (tx[i] - px[i]) * k; vy[i] += (ty[i] - py[i]) * k; vz[i] += (tz[i] - pz[i]) * k;
      const damp = 0.9 + 0.06 * (1 - intro);
      vx[i] *= damp; vy[i] *= damp; vz[i] *= damp;
      px[i] += vx[i]; py[i] += vy[i]; pz[i] += vz[i];
      cr[i] += (tr[i] - cr[i]) * 0.04; cg[i] += (tg[i] - cg[i]) * 0.04; cb[i] += (tb[i] - cb[i]) * 0.04; br[i] += (tbr[i] - br[i]) * 0.06;
      // 旋转 + 透视
      const x1 = px[i] * cyw - pz[i] * syw, z1 = px[i] * syw + pz[i] * cyw;
      const y1 = py[i] * cp - z1 * sp, z2 = py[i] * sp + z1 * cp;
      const f = 1 / (1 + z2 * 0.3);
      if (f <= 0) continue;
      const a = br[i] * dim * Math.min(1, f * 0.9);
      if (a < 0.02) continue;
      const sz = (small ? 1.6 : 1.8) * f;
      ctx.fillStyle = `rgba(${cr[i] | 0},${cg[i] | 0},${cb[i] | 0},${a.toFixed(2)})`;
      ctx.fillRect(ox + x1 * scale * f - sz / 2, oy + y1 * scale * f - sz / 2, sz, sz);
    }
    requestAnimationFrame(frame);
  }
  resize();
  requestAnimationFrame(frame);
})();
