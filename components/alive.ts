// The cat, as WGSL: one still picture, bent where something in it moves. Lengths are parts of the picture's side, angles
// radians.
export const ALIVE = /* wgsl */ `
struct Uniforms { ink: vec3f, breath: f32, sway: f32, flick: f32, whole: f32 }

// The shadow in the picture, in the blue that the desk has at first.
const INK = vec3f(84.0, 116.0, 154.0) / 255.0;

// The middle of the curled up body, and where the tail bends: at its root, and where its tip begins.
const BODY = vec2f(0.48, 0.364);
const ROOT = vec2f(0.537, 0.735);
const TIP = vec2f(0.72, 0.914);

fn turned(p: vec2f, about: vec2f, by: f32) -> vec2f {
  let d = p - about;
  return about + vec2f(cos(by) * d.x - sin(by) * d.y, sin(by) * d.x + cos(by) * d.y);
}

fn shade(uv: vec2f) -> vec4f {
  // The tail is what lies outside the body: it hangs down and turns to the right. For every point of the
  // picture as it is seen this finds where it was before: all of the tail is turned back, then its tip.
  let tail = smoothstep(0.385, 0.46, distance(uv, BODY));
  let below = uv.y + 1.2 * max(0.0, uv.x - 0.56);
  var p = turned(uv, ROOT, -uniforms.sway * tail * smoothstep(0.70, 0.84, below));
  p = turned(p, TIP, -uniforms.flick * tail * smoothstep(0.67, 0.80, p.x));
  // A breath lifts the flank; the head and the paws lie still.
  let out = p - BODY;
  let flank = smoothstep(-0.5, 0.6, dot(out / max(length(out), 0.001), vec2f(0.35, -0.94)));
  p = BODY + out / (1.0 + 0.022 * uniforms.breath * flank * (1.0 - tail));
  var cat = sample_content(p);
  // Nothing about it is blue but its shadow, which takes on the colour of the desk.
  let shadow = clamp((cat.b - cat.r) / (INK.b - INK.r), 0.0, cat.a);
  cat = vec4f(cat.rgb + shadow * (uniforms.ink - INK), cat.a);
  // Under letters there is only what looks out, or the rest would shine through them as they fade.
  return cat * mix(smoothstep(0.65, 0.71, uv.y), 1.0, uniforms.whole);
}`;
