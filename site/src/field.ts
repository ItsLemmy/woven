export function field(card: HTMLElement, art: HTMLElement) {
  const reduce = matchMedia("(prefers-reduced-motion: reduce)");
  if (reduce.matches || !("IntersectionObserver" in window) || !("ResizeObserver" in window))
    return;
  const canvas = document.createElement("canvas");
  const pen = canvas.getContext("2d");
  const sheet = document.createElement("canvas");
  const tiles = sheet.getContext("2d");
  if (!pen || !tiles) return;
  canvas.className = "end-live";
  canvas.setAttribute("aria-hidden", "true");
  card.prepend(canvas);

  const RAMP = " .·:-=+*#";
  const GLYPHS = `${RAMP}-/\\|`;
  const [FLAT, UP, DOWN, WALL] = [9, 10, 11, 12];
  const lines = (art.textContent ?? "").split("\n");
  if (!lines.at(-1)) lines.pop();
  const levels = lines.map((line) => Array.from(line, (char) => Math.max(0, RAMP.indexOf(char))));
  const deep = levels.length;
  const INK = "#161618";
  const GLOW = "#a8644a";
  const SHADES = 12;

  const hash = (x: number, y: number) => {
    let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263)) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  };
  const noise = (x: number, y: number) => {
    const xi = Math.floor(x);
    const yi = Math.floor(y);
    const u = (x - xi) * (x - xi) * (3 - 2 * (x - xi));
    const v = (y - yi) * (y - yi) * (3 - 2 * (y - yi));
    const a = hash(xi, yi);
    const b = hash(xi + 1, yi);
    const c = hash(xi, yi + 1);
    const d = hash(xi + 1, yi + 1);
    return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
  };

  let ratio = 1;
  let cw = 0;
  let ch = 0;
  let tw = 0;
  let th = 0;
  let ax = 0;
  let ay = 0;
  let c0 = 0;
  let r0 = 0;
  let wide = 0;
  let tall = 0;
  let heat = new Float32Array(0);
  let cord = new Int16Array(0);
  const hole = { x: 0, y: 0, rx: 1, ry: 1 };
  const button = card.querySelector<HTMLElement>(".button");
  const spot = { x: 0, y: 0 };

  const layout = () => {
    const box = card.getBoundingClientRect();
    if (!box.width) return;
    ratio = Math.min(devicePixelRatio || 1, 2);
    canvas.width = Math.round(box.width * ratio);
    canvas.height = Math.round(box.height * ratio);
    const style = getComputedStyle(art);
    const size = parseFloat(style.fontSize);
    const probe = document.createElement("span");
    probe.textContent = "M".repeat(100);
    art.append(probe);
    cw = probe.getBoundingClientRect().width / 100;
    probe.remove();
    ch = size * 1.2;
    const family = style.fontFamily.replace(/ui-monospace,\s*/, "");
    const place = art.getBoundingClientRect();
    ax = place.left - box.left;
    ay = place.top - box.top;
    c0 = -Math.ceil(ax / cw);
    r0 = -Math.ceil(ay / ch);
    wide = Math.ceil((box.width - ax) / cw) - c0;
    tall = Math.ceil((box.height - ay) / ch) - r0;
    heat = new Float32Array(wide * tall);
    cord = new Int16Array(wide * tall);

    tw = Math.ceil(cw * ratio);
    th = Math.ceil(ch * ratio);
    sheet.width = tw * GLYPHS.length;
    sheet.height = th * SHADES * 2;
    tiles.font = `400 ${size * ratio}px ${family}`;
    tiles.textAlign = "center";
    tiles.textBaseline = "middle";
    for (let colour = 0; colour < 2; colour++) {
      tiles.fillStyle = colour ? GLOW : INK;
      for (let shade = 0; shade < SHADES; shade++) {
        tiles.globalAlpha = (shade + 1) / SHADES;
        for (let glyph = 0; glyph < GLYPHS.length; glyph++) {
          tiles.fillText(
            GLYPHS[glyph] ?? "",
            glyph * tw + tw / 2,
            (colour * SHADES + shade) * th + th / 2,
          );
        }
      }
    }

    const words = [...card.children].filter((child) => child !== art && child !== canvas);
    const top = Math.min(...words.map((word) => word.getBoundingClientRect().top)) - box.top;
    const foot = Math.max(...words.map((word) => word.getBoundingClientRect().bottom)) - box.top;
    hole.x = box.width / 2;
    hole.y = (top + foot) / 2;
    hole.rx = Math.min(box.width / 2, 420);
    hole.ry = (foot - top) / 2 + 48;
    const press = button?.getBoundingClientRect();
    spot.x = press ? press.left + press.width / 2 - box.left : hole.x;
    spot.y = press ? press.top + press.height / 2 - box.top : foot;
  };

  const pointer = { x: 0, y: 0, in: false };
  const rings: { x: number; y: number; t: number; s: number }[] = [];
  let pointed = false;
  let pull = 0;
  let next = 1.2;
  let clock = 0;
  const local = (event: PointerEvent) => {
    const box = card.getBoundingClientRect();
    pointer.x = event.clientX - box.left;
    pointer.y = event.clientY - box.top;
  };
  card.addEventListener("pointermove", (event) => {
    local(event);
    pointer.in = event.pointerType !== "touch";
  });
  card.addEventListener("pointerleave", () => (pointer.in = false));
  card.addEventListener("pointerdown", (event) => {
    local(event);
    rings.push({ x: pointer.x, y: pointer.y, t: clock, s: 1.4 });
  });
  const lean = (on: boolean) => () => {
    pointed = on;
    if (on) next = Math.min(next, clock + 0.15);
  };
  for (const [name, on] of [
    ["pointerenter", true],
    ["pointerleave", false],
    ["focus", true],
    ["blur", false],
  ] as const) {
    button?.addEventListener(name, lean(on));
  }

  const SPEED = 360;
  const LIFE = 2.6;
  const BAND = 54;

  const draw = (t: number, dt: number) => {
    pull += ((pointed ? 1 : 0) - pull) * Math.min(1, dt * 3.5);
    if (t >= next) {
      rings.push({ x: spot.x, y: spot.y, t, s: 0.7 + 0.45 * pull });
      next = t + (pointed ? 1.1 : 5);
    }
    while (rings.length && t - (rings[0]?.t ?? t) > LIFE) rings.shift();

    const keep = Math.pow(0.05, dt);
    for (let i = 0; i < heat.length; i++) heat[i] = (heat[i] ?? 0) * keep;
    if (pointer.in) {
      const pc = (pointer.x - ax) / cw;
      const pr = (pointer.y - ay) / ch;
      const reach = 12;
      for (let r = Math.floor(pr - reach / 2); r <= pr + reach / 2; r++) {
        for (let c = Math.floor(pc - reach); c <= pc + reach; c++) {
          const i = (r - r0) * wide + (c - c0);
          if (r < r0 || r >= r0 + tall || c < c0 || c >= c0 + wide) continue;
          const d = Math.hypot((c - pc) / reach, (r - pr) / (reach / 2));
          if (d < 1) heat[i] = Math.max(heat[i] ?? 0, (1 - d) * (1 - d));
        }
      }
    }

    cord.fill(0);
    const sc = (spot.x - ax) / cw;
    const sr = (spot.y - ay) / ch;
    const base = deep * 0.44;
    const lift = 1 + pull * 0.4;
    const path = (strand: number, c: number) => {
      const y =
        base +
        lift * 3.4 * Math.sin(c * 0.062 + t * 0.55 + strand * Math.PI) +
        1.5 * Math.sin(c * (0.14 + strand * 0.03) - t * (0.8 - strand * 0.3));
      const w = pull * Math.exp(-(((c - sc) / 26) ** 2));
      return { y: y + (sr - y) * w, w };
    };
    let crossings = 0;
    let side = 0;
    for (let c = c0; c < c0 + wide; c++) {
      const a = path(0, c);
      const b = path(1, c);
      const now = Math.sign(a.y - b.y);
      if (side && now && now !== side) crossings++;
      if (now) side = now;
      const over = crossings % 2;
      const near = Math.abs(a.y - b.y) < 1.6;
      for (const strand of over ? [0, 1] : [1, 0]) {
        const from = strand ? b : a;
        if (near && strand !== over) continue;
        const to = path(strand, c + 1);
        const ra = Math.round(from.y);
        const rb = Math.round(to.y);
        const step = Math.sign(rb - ra);
        const glyph = step < 0 ? UP : step > 0 ? DOWN : FLAT;
        for (let r = ra; ; r += step || 1) {
          const behind = (levels[r]?.[c] ?? 0) >= 6 && from.w < 0.3;
          const i = (r - r0) * wide + (c - c0);
          if (!behind && r >= r0 && r < r0 + tall) {
            const steep = Math.abs(rb - ra) > 1 && r !== ra && r !== rb;
            cord[i] = ((steep ? WALL : glyph) + 1) * 2 + strand;
          }
          if (!step || r === rb - step || Math.abs(rb - ra) <= 1) break;
        }
      }
    }

    pen.clearRect(0, 0, canvas.width, canvas.height);
    const fadeTo = deep * 0.45;
    for (let r = r0; r < r0 + tall; r++) {
      const y = ay + r * ch;
      const row = levels[r];
      for (let c = c0; c < c0 + wide; c++) {
        const x = ax + c * cw;
        const i = (r - r0) * wide + (c - c0);
        let level = 0;
        let alpha = 0;
        let warm = 0;
        const marked = cord[i] ?? 0;
        let glyph = -1;
        if (marked) {
          glyph = (marked >> 1) - 1;
          warm = marked & 1;
          alpha = (warm ? 0.85 : 0.7) + 0.15 * pull;
        } else {
          const ground = row?.[c] ?? 0;
          if (ground) {
            const shade = noise(c * 0.05 - t * 0.32, r * 0.11 + t * 0.04);
            const shimmer = noise(c * 0.6 + 50, r * 0.6 - t * 1.6) - 0.5;
            const v = (ground / 8) * (0.45 + shade * 1.1) + shimmer * 0.14;
            level = v * 8;
            alpha =
              (0.1 + 0.24 * Math.min(1, Math.max(0, v))) * Math.min(1, Math.max(0, r / fadeTo));
          } else if (r < 0) {
            const cloud =
              noise(c * 0.018 - t * 0.16, r * 0.5 + 9) * 0.7 +
              noise(c * 0.07 - t * 0.28, r * 0.9) * 0.3;
            if (cloud > 0.68) {
              const v = (cloud - 0.68) / 0.32;
              level = 1 + v * 1.6;
              alpha = 0.05 + 0.1 * v;
            }
          }
          const gx = (x - spot.x) / 380;
          const gy = (y - spot.y) / 260;
          let lit = (heat[i] ?? 0) + pull * 0.42 * Math.exp(-(gx * gx + gy * gy));
          for (const ring of rings) {
            const age = t - ring.t;
            const off = (Math.hypot(x - ring.x, (y - ring.y) * 1.4) - age * SPEED) / BAND;
            if (off > -3 && off < 3) lit += ring.s * Math.exp(-off * off) * (1 - age / LIFE);
          }
          if (lit > 0.03) {
            const dust = 0.35 + 0.65 * noise(c * 0.35 + t * 0.4, r * 0.5);
            level = Math.max(level, lit * 8.5 * dust);
            alpha += lit * 0.95;
            warm = lit > 0.08 ? 1 : 0;
          }
          const dx = (x - hole.x) / hole.rx;
          const dy = (y - hole.y) / hole.ry;
          const e = dx * dx + dy * dy;
          if (e < 1.2) alpha *= 0.15 + 0.85 * Math.max(0, (e - 0.55) / 0.65);
          glyph = Math.min(8, Math.round(level));
        }
        const shade = Math.min(SHADES, Math.round(alpha * SHADES));
        if (glyph < 1 || shade < 1) continue;
        pen.drawImage(
          sheet,
          glyph * tw,
          (warm * SHADES + shade - 1) * th,
          tw,
          th,
          Math.round(x * ratio),
          Math.round(y * ratio),
          tw,
          th,
        );
      }
    }
  };

  let frame = 0;
  let last = 0;
  const tick = (now: number) => {
    frame = requestAnimationFrame(tick);
    const dt = Math.min(0.05, now / 1000 - last);
    last = now / 1000;
    clock += dt;
    draw(clock, dt);
    card.classList.add("live");
  };
  const run = (on: boolean) => {
    cancelAnimationFrame(frame);
    if (!on) return;
    last = performance.now() / 1000;
    frame = requestAnimationFrame(tick);
  };
  new ResizeObserver(layout).observe(card);
  const sight = new IntersectionObserver(([entry]) => run(!!entry?.isIntersecting), {
    rootMargin: "80px",
  });
  sight.observe(card);
  reduce.addEventListener("change", () => {
    if (!reduce.matches) return;
    sight.disconnect();
    run(false);
    canvas.remove();
    card.classList.remove("live");
  });
}
