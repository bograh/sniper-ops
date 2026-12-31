// Reference ballistics tables generated with the browser prototype's maths
// (reference/sniper-ops.html: integrate(), computeZero()). Run with:
//   node tools/golden/ballistics.mjs > tests/golden/ballistics.json
const G = 9.81, FIXED_DT = 1 / 120;
const WEAPONS = [
  { id: 'm24', v: 790, drag: 0.13, windK: 0.66 },
  { id: 'sr25', v: 780, drag: 0.14, windK: 0.7 },
  { id: 'awm', v: 915, drag: 0.085, windK: 0.48 },
  { id: 'm82', v: 860, drag: 0.07, windK: 0.36 },
  { id: 'mk22', v: 880, drag: 0.09, windK: 0.5 },
  { id: 'vss', v: 300, drag: 0.2, windK: 1.4 },
];
function integrate(p, v, dt, wind, w) {
  v.y -= G * dt;
  v.x += wind.x * w.windK * dt;
  v.z += wind.z * w.windK * dt;
  v.x *= 1 - w.drag * dt; v.y *= 1 - w.drag * dt; v.z *= 1 - w.drag * dt;
  p.x += v.x * dt; p.y += v.y * dt; p.z += v.z * dt;
}
function launch(w, ang) { return { p: { x: 0, y: 0, z: 0 }, v: { x: 0, y: Math.sin(ang) * w.v, z: -Math.cos(ang) * w.v } }; }
function computeZero(w) {
  const still = { x: 0, z: 0 }; let ang = 0;
  for (let it = 0; it < 5; it++) {
    const { p, v } = launch(w, ang); let prev = { ...p };
    while (p.z > -100) { prev = { ...p }; integrate(p, v, FIXED_DT, still, w); }
    const t = (-100 - prev.z) / (p.z - prev.z); ang += -(prev.y + (p.y - prev.y) * t) / 100;
  }
  return ang;
}
function samples(w, ang, wind, step, max) {
  const { p, v } = launch(w, ang); let prev = { ...p }, time = 0, next = step; const out = [];
  while (next <= max && p.z > -(max + 100) && p.y > -2000) {
    prev = { ...p }; integrate(p, v, FIXED_DT, wind, w); time += FIXED_DT;
    while (-p.z >= next && next <= max) {
      const f = (-next - prev.z) / (p.z - prev.z);
      out.push({ range_m: next, drop_m: prev.y + (p.y - prev.y) * f, drift_m: prev.x + (p.x - prev.x) * f, time_s: time - FIXED_DT + FIXED_DT * f });
      next += step;
    }
  }
  return out;
}
const CROSSWIND = { x: 5, z: 0 };
const tables = WEAPONS.map((w) => {
  const zero = computeZero(w);
  return { id: w.id, zero_angle_rad: zero, crosswind_mps: CROSSWIND.x,
    still_air: samples(w, zero, { x: 0, z: 0 }, 100, 1200), crosswind: samples(w, zero, CROSSWIND, 100, 1200) };
});
console.log(JSON.stringify({ dt: FIXED_DT, gravity: G, weapons: tables }, null, 1));
