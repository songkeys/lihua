// The desk, as WGSL. It stands at a window: the light that comes in falls on what the user has in hand, and floods all
// of the desk once there is nothing left on it. It is drawn when something changes and costs nothing otherwise. All
// lengths are points.
export const DESK = /* wgsl */ `
struct Uniforms {
  desk: vec3f, edge: vec3f, light: vec3f, beam: vec3f,
  at: vec2f, reach: f32, grain: f32,
  words: vec2f, lean: f32, sun: f32,
  pool: f32, shaft: f32, fall: f32, flood: f32,
}

// A pane of the window with the bar beside it, and how wide that is.
const PANE = vec2f(251.0, 423.0);
const BAR = 15.0;

// pcg2d by Mark Jarzynski and Marc Olano, "Hash Functions for GPU Rendering" (2020). MIT License, see light.LICENSE.
fn pcg(v: vec2u) -> vec2u {
  var x = v * 1664525u + vec2u(1013904223u);
  x.x += x.y * 1664525u;
  x.y += x.x * 1664525u;
  x = x ^ (x >> vec2u(16u));
  x.x += x.y * 1664525u;
  x.y += x.x * 1664525u;
  return x ^ (x >> vec2u(16u));
}
fn cell(p: vec2f) -> vec2f {
  return vec2f(pcg(bitcast<vec2u>(vec2i(floor(p))))) / 4294967295.0;
}

// How much is seen of what lies between two edges, each of them this soft.
fn within(x: f32, low: f32, high: f32, soft: f32) -> f32 {
  return smoothstep(low - soft, low + soft, x) - smoothstep(high - soft, high + soft, x);
}

// The light of the window: four panes wide and two high, the softer and the weaker the further it fell. It falls a
// little askew. However it leans, \`words\` is in the middle of a pane.
fn panes(p: vec2f) -> f32 {
  let pane = PANE * max(1.0, nsh.size.y / 900.0);
  let q = p - uniforms.words;
  let x = q.x + q.y * uniforms.lean;
  let y = q.y + 0.09 * q.x - 0.48 * pane.y;
  let soft = max(8.0, 12.0 + 0.014 * y);
  var lit = within(x, -1.5 * pane.x, 2.5 * pane.x, soft) * within(y, -pane.y, pane.y, soft);
  lit *= 1.0 - within(y, -0.5 * BAR, 0.5 * BAR, soft);
  for (var bar = -0.5; bar < 2.0; bar += 1.0) {
    lit *= 1.0 - within(x, bar * pane.x - 0.5 * BAR, bar * pane.x + 0.5 * BAR, soft);
  }
  return lit * exp(-uniforms.fall * (y / pane.y + 1.0) / 2.0);
}

fn shade(uv: vec2f) -> vec4f {
  let p = uv * nsh.size;
  let q = (p - uniforms.at) / (uniforms.reach * vec2f(1.3, 1.0));
  let far = dot(q, q);
  // What is out of reach of the light is a little darker the further it is.
  var rgb = mix(uniforms.desk, uniforms.edge, 1.0 - exp(-0.24 * far));
  // A soft pool of it in which the window can just be told, or all that falls in at the window.
  let window = panes(p);
  let pool = uniforms.pool * exp(-1.5 * far) * mix(1.0, window, 0.4 * uniforms.sun);
  let shaft = uniforms.shaft * exp(-0.1 * far) * window * uniforms.sun;
  rgb = mix(rgb, uniforms.light, pool * (1.0 - uniforms.flood));
  rgb = mix(rgb, uniforms.beam, shaft * uniforms.flood);
  // The tooth of the desk. It also hides the steps that rounding to 8 bits makes in so soft a gradient.
  let tooth = cell(p * nsh.scale);
  rgb += vec3f((tooth.x + tooth.y - 1.0) * uniforms.grain);
  return vec4f(rgb, 1.0);
}`;
