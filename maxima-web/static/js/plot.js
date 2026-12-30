/**
 * Offline HTML5 Canvas renderer for plot2d and plot3d (zero external CDN deps).
 */

const PALETTE = ['#2563eb', '#dc2626', '#16a34a', '#9333ea', '#ea580c', '#0891b2'];

export function renderPlot2D(canvas, data) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  const pad = { l: 52, r: 20, t: 24, b: 38 };
  const pw = Math.max(10, w - pad.l - pad.r);
  const ph = Math.max(10, h - pad.t - pad.b);

  const [xMin, xMax] = data.x_bounds;
  const [yMin, yMax] = data.y_bounds;
  const mapX = x => pad.l + ((x - xMin) / (xMax - xMin)) * pw;
  const mapY = y => pad.t + ph - ((y - yMin) / (yMax - yMin)) * ph;

  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = '#0f172a08';
  ctx.fillRect(pad.l, pad.t, pw, ph);

  // Axes
  ctx.strokeStyle = '#64748b';
  ctx.lineWidth = 1;
  ctx.strokeRect(pad.l, pad.t, pw, ph);

  if (yMin <= 0 && yMax >= 0) {
    const y0 = mapY(0);
    ctx.beginPath();
    ctx.moveTo(pad.l, y0);
    ctx.lineTo(pad.l + pw, y0);
    ctx.strokeStyle = '#94a3b8';
    ctx.stroke();
  }
  if (xMin <= 0 && xMax >= 0) {
    const x0 = mapX(0);
    ctx.beginPath();
    ctx.moveTo(x0, pad.t);
    ctx.lineTo(x0, pad.t + ph);
    ctx.strokeStyle = '#94a3b8';
    ctx.stroke();
  }

  // Labels
  ctx.fillStyle = '#475569';
  ctx.font = '11px monospace';
  ctx.textAlign = 'center';
  ctx.fillText(xMin.toFixed(2), pad.l, h - 14);
  ctx.fillText(((xMin + xMax) / 2).toFixed(2), pad.l + pw / 2, h - 14);
  ctx.fillText(xMax.toFixed(2), pad.l + pw, h - 14);

  ctx.textAlign = 'right';
  ctx.fillText(yMax.toFixed(2), pad.l - 6, pad.t + 10);
  ctx.fillText(((yMin + yMax) / 2).toFixed(2), pad.l - 6, pad.t + ph / 2 + 4);
  ctx.fillText(yMin.toFixed(2), pad.l - 6, pad.t + ph);

  // Curves (disjoint segments avoid vertical bars at asymptotes)
  (data.series || []).forEach((s, idx) => {
    ctx.strokeStyle = PALETTE[idx % PALETTE.length];
    ctx.lineWidth = 2;
    (s.segments || []).forEach(seg => {
      if (seg.length < 2) return;
      ctx.beginPath();
      seg.forEach(([x, y], i) => {
        const cx = mapX(x);
        const cy = mapY(y);
        if (i === 0) ctx.moveTo(cx, cy);
        else ctx.lineTo(cx, cy);
      });
      ctx.stroke();
    });
  });
}

export function renderPlot3DHeatmap(canvas, data) {
  const ctx = canvas.getContext('2d');
  if (!ctx || !data.series || !data.series.length) return;
  const grid = data.series[0].grid;
  if (!grid || !grid.length) return;

  const w = canvas.width;
  const h = canvas.height;
  const pad = { l: 48, r: 54, t: 20, b: 36 };
  const pw = Math.max(10, w - pad.l - pad.r);
  const ph = Math.max(10, h - pad.t - pad.b);

  const [zMin, zMax] = data.z_bounds || [-1, 1];
  const zSpan = Math.max(1e-12, zMax - zMin);
  const ny = grid.length;
  const nx = grid[0].length;
  const cw = pw / nx;
  const ch = ph / ny;

  ctx.clearRect(0, 0, w, h);
  for (let j = 0; j < ny; j++) {
    for (let i = 0; i < nx; i++) {
      const z = grid[j][i];
      if (z === null || z === undefined) {
        ctx.fillStyle = '#e2e8f0';
      } else {
        const t = Math.max(0, Math.min(1, (z - zMin) / zSpan));
        const r = Math.round(255 * t);
        const g = Math.round(180 * (1 - Math.abs(t - 0.5) * 2));
        const b = Math.round(255 * (1 - t));
        ctx.fillStyle = `rgb(${r},${g},${b})`;
      }
      ctx.fillRect(pad.l + i * cw, pad.t + (ny - 1 - j) * ch, Math.ceil(cw), Math.ceil(ch));
    }
  }

  // Color ramp legend
  const lx = pad.l + pw + 12;
  for (let k = 0; k < ph; k++) {
    const t = 1 - k / ph;
    const r = Math.round(255 * t);
    const g = Math.round(180 * (1 - Math.abs(t - 0.5) * 2));
    const b = Math.round(255 * (1 - t));
    ctx.fillStyle = `rgb(${r},${g},${b})`;
    ctx.fillRect(lx, pad.t + k, 12, 2);
  }
  ctx.fillStyle = '#475569';
  ctx.font = '10px monospace';
  ctx.textAlign = 'left';
  ctx.fillText(zMax.toFixed(1), lx + 16, pad.t + 10);
  ctx.fillText(zMin.toFixed(1), lx + 16, pad.t + ph);
}
