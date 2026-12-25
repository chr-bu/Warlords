struct Light { p: vec4f, c: vec4f };
struct Globals {
  vp: mat4x4f, ivp: mat4x4f, sh: array<mat4x4f, 3>,
  cam: vec4f,      // xyz, time
  focus: vec4f,    // xyz, distance
  sun: vec4f,      // direction to the light, strength
  sunc: vec4f,     // colour, night 0..1
  skyc: vec4f,     // zenith, snow
  horc: vec4f,     // horizon, wet
  ambg: vec4f,     // ground bounce, cloud
  fog: vec4f,      // density, height falloff, leaf density, wind strength
  grass1: vec4f,   // a: borders
  grass2: vec4f,   // a: number of lights
  leaf1: vec4f, leaf2: vec4f, crop: vec4f, // crop a: how far the air has moved
  misc: vec4f,     // cascade radii xyz, precipitation kind (1 rain 2 snow)
  screen: vec4f,   // w, h, lighter drawing, real sun height
  realms: array<vec4f, 5>,
  lights: array<Light, 32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var hmap: texture_2d<f32>;
@group(0) @binding(2) var smap: texture_2d<f32>;
@group(0) @binding(3) var lin: sampler;
@group(1) @binding(0) var shadow: texture_depth_2d_array;
@group(1) @binding(1) var scmp: sampler_comparison;
@group(1) @binding(2) var<uniform> cascade: vec4u;

const SIZE = 1024.0;

fn h1(p: vec2f) -> f32 {
  var q = fract(vec3f(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
fn vn(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(h1(i), h1(i + vec2f(1, 0)), u.x), mix(h1(i + vec2f(0, 1)), h1(i + vec2f(1, 1)), u.x), u.y);
}
fn fb(p0: vec2f) -> f32 {
  var p = p0; var a = 0.5; var s = 0.0;
  for (var i = 0; i < 4; i++) { s += vn(p) * a; a *= 0.5; p = p * 2.03 + vec2f(17.3, 9.1); }
  return s / 0.9375;
}
fn height(p: vec2f) -> f32 { return textureSampleLevel(hmap, lin, (p + 0.5) / SIZE, 0.0).r; }
fn gnormal(p: vec2f, e: f32) -> vec3f {
  return normalize(vec3f(height(p - vec2f(e, 0)) - height(p + vec2f(e, 0)), 2.0 * e, height(p - vec2f(0, e)) - height(p + vec2f(0, e))));
}

// ---------------------------------------------------------------- wind and flowers
const WD = vec2f(0.894, 0.447);
// Gusts are long fronts that travel over the land; grass, corn, trees, flags and smoke all feel the same ones.
fn wind(p: vec2f) -> f32 {
  let q = p - WD * g.crop.a;
  let front = vn(vec2f(dot(q, WD) * 0.055, dot(q, vec2f(-WD.y, WD.x)) * 0.02));
  return g.fog.a * (0.22 + 1.15 * front * front + 0.3 * vn(q * 0.17));
}
const BLOOM = array<vec3f, 6>(vec3f(0.86, 0.62, 0.05), vec3f(0.74, 0.07, 0.035), vec3f(0.84, 0.83, 0.76), vec3f(0.20, 0.25, 0.78), vec3f(0.78, 0.33, 0.50), vec3f(0.48, 0.24, 0.70));
// How flowery the grass is here, and which flowers (a place in BLOOM).
fn meadow(p: vec2f) -> vec2f {
  let a = vn(p * 0.024 + 11.0) * 0.68 + vn(p * 0.1 + 5.0) * 0.32;
  return vec2f(smoothstep(0.5, 0.68, a), clamp(vn(p * 0.016 + 50.0) * 1.5 - 0.25, 0.0, 0.999) * 6.0);
}

// ---------------------------------------------------------------- light
fn sky(d: vec3f) -> vec3f {
  let up = max(d.y, 0.0);
  var c = mix(g.horc.rgb, g.skyc.rgb, pow(clamp(up * 1.5, 0.0, 1.0), 0.55));
  let s = max(dot(d, g.sun.xyz), 0.0);
  let day = 1.0 - g.sunc.a;
  c += g.sunc.rgb * (pow(s, 7.0) * 0.16 + pow(s, 90.0) * 0.4) * (1.0 - g.ambg.a * 0.7);
  return c;
}
fn cloudshade(p: vec3f) -> f32 {
  let q = (p.xz + g.sun.xz / max(g.sun.y, 0.2) * (90.0 - p.y)) * 0.0075 + vec2f(g.cam.w * 0.011, g.cam.w * 0.004);
  let n = fb(q);
  let k = g.ambg.a;
  return 1.0 - smoothstep(0.74 - k * 0.5, 0.92 - k * 0.35, n) * 0.62;
}
fn shade_at(p: vec3f, n: vec3f, px: vec2f) -> f32 {
  let d = length(p - g.focus.xyz);
  var c = 2;
  if (d < g.misc.x * 0.9) { c = 0; } else if (d < g.misc.y * 0.9) { c = 1; } else if (d > g.misc.z * 0.95) { return 1.0; }
  let r = g.misc[c];
  let q = g.sh[c] * vec4f(p + n * (0.02 + r * 0.0013), 1.0);
  let uv = q.xy * vec2f(0.5, -0.5) + 0.5;
  let a = h1(px) * 6.283;
  let rot = mat2x2f(cos(a), sin(a), -sin(a), cos(a));
  var s = 0.0;
  let w = 1.3 / f32(textureDimensions(shadow).x);
  var o = array<vec2f, 6>(vec2f(0.2, 0.1), vec2f(-0.7, 0.4), vec2f(0.5, -0.8), vec2f(0.8, 0.6), vec2f(-0.3, -0.7), vec2f(-0.1, 0.95));
  for (var i = 0; i < 6; i++) { s += textureSampleCompareLevel(shadow, scmp, uv + rot * o[i] * w, c, q.z - 0.0004); }
  return mix(s / 6.0, 1.0, smoothstep(0.8, 0.95, d / g.misc.z));
}
fn lamps(p: vec3f, n: vec3f) -> vec3f {
  var s = vec3f(0.0);
  for (var i = 0u; i < u32(g.grass2.a); i++) {
    let l = g.lights[i];
    let d = l.p.xyz - p; let q = length(d);
    if (q < l.p.w) {
      let f = 1.0 - q / l.p.w;
      s += l.c.rgb * f * f * (0.35 + 0.65 * max(dot(n, d / max(q, 0.01)), 0.0));
    }
  }
  return s;
}
fn lit(alb: vec3f, p: vec3f, n: vec3f, px: vec2f, thin: f32) -> vec3f {
  let nl = dot(n, g.sun.xyz);
  let w = mix(max(nl, 0.0), nl * 0.5 + 0.5, thin * 0.55);
  let sh = shade_at(p, n, px) * cloudshade(p);
  let amb = mix(g.ambg.rgb, g.skyc.rgb * 0.75 + g.horc.rgb * 0.4, n.y * 0.5 + 0.5);
  let v = normalize(g.cam.xyz - p);
  let back = thin * pow(max(dot(-v, g.sun.xyz), 0.0), 3.0) * 0.5;
  var c = alb * (g.sunc.rgb * g.sun.w * (w + back) * sh + amb);
  c += alb * lamps(p, n) * (0.25 + 0.75 * g.sunc.a);
  return c;
}
fn fogged(c: vec3f, p: vec3f) -> vec3f {
  let d = p - g.cam.xyz; let l = length(d);
  let low = exp(-max(p.y, 0.0) * g.fog.y);
  let f = 1.0 - exp(-max(l - g.focus.w * 0.75, 0.0) * g.fog.x * (0.35 + 0.65 * low));
  let dir = d / l;
  return mix(c, sky(normalize(vec3f(dir.x, max(dir.y, 0.02), dir.z))), clamp(f, 0.0, 0.97));
}

// ---------------------------------------------------------------- terrain
struct TV { @builtin(position) pos: vec4f, @location(0) p: vec3f };
fn terrain_p(v: vec4u, o: vec4f) -> vec3f {
  let q = vec2i(o.xy + vec2f(v.xy));
  let c = clamp(q, vec2i(0), vec2i(1023));
  return vec3f(vec2f(c), 0.0).xzy + vec3f(0.0, textureLoad(hmap, c, 0).r - f32(v.z) * 2.5, 0.0);
}
@vertex fn vs_terrain(@location(0) v: vec4u, @location(1) o: vec4f) -> TV {
  let p = terrain_p(v, o);
  return TV(g.vp * vec4f(p, 1.0), p);
}
@vertex fn vs_terrain_sh(@location(0) v: vec4u, @location(1) o: vec4f) -> @builtin(position) vec4f {
  return g.sh[cascade.x] * vec4f(terrain_p(v, o), 1.0);
}
fn ground(p: vec3f, n0: vec3f) -> vec3f {
  let sp = textureSampleLevel(smap, lin, (p.xz + 0.5) / SIZE, 0.0);
  let big = fb(p.xz * 0.028); let mid = fb(p.xz * 0.21 + 40.0); let fine = vn(p.xz * 2.6);
  let slope = 1.0 - n0.y;
  var c = mix(g.grass1.rgb, g.grass2.rgb, clamp(big * 1.5 - 0.35 + (mid - 0.5) * 0.7 - sp.b * 0.35, 0.0, 1.0));
  c *= (0.84 + 0.32 * mid + 0.08 * fine) * 0.8;
  // Heather and scree higher up, then bare rock.
  let hi = smoothstep(14.0, 32.0, p.y + (mid - 0.5) * 12.0);
  c = mix(c, vec3f(0.25, 0.24, 0.17) * (0.8 + mid * 0.5), hi * 0.65);
  let strata = 0.88 + 0.12 * sin(p.y * 1.1 + big * 16.0 + mid * 7.0);
  let rock = vec3f(0.33, 0.315, 0.295) * strata * (0.7 + mid * 0.55);
  c = mix(c, rock, smoothstep(0.17, 0.32, slope + (mid - 0.5) * 0.13 + hi * 0.05));
  // Beach.
  let sand = vec3f(0.60, 0.52, 0.36) * (0.86 + 0.2 * fine * mid);
  c = mix(c, sand, (1.0 - smoothstep(0.55, 1.5, p.y + (mid - 0.5) * 1.1)) * (1.0 - smoothstep(0.2, 0.4, slope)));
  c = mix(c, sand * 0.55, 1.0 - smoothstep(-0.1, 0.35, p.y));
  // Fields and trodden paths.
  let soil = vec3f(0.235, 0.165, 0.105) * (0.8 + 0.4 * fine) * (0.85 + mid * 0.3);
  c = mix(c, soil, sp.g * 0.9);
  let path = vec3f(0.44, 0.35, 0.235) * (0.82 + 0.3 * mid + 0.08 * fine);
  c = mix(c, path, smoothstep(0.16, 0.62, sp.r + (mid - 0.5) * 0.28) * 0.9);
  // Rain darkens, snow covers.
  c *= 1.0 - g.horc.a * 0.22 * (1.0 - g.skyc.a);
  let lay = g.skyc.a * 1.25 + smoothstep(30.0, 46.0, p.y + mid * 9.0) * 0.9;
  let sn = smoothstep(0.35, 0.85, lay - slope * 1.6 + (mid - 0.5) * 0.7 - sp.r * 0.45 * g.skyc.a) * smoothstep(0.1, 0.9, p.y);
  return mix(c, vec3f(0.83, 0.87, 0.93), sn * 0.95);
}
@fragment fn fs_terrain(i: TV) -> @location(0) vec4f {
  let far = clamp(length(i.p - g.cam.xyz) / 260.0, 0.0, 1.0);
  let n0 = gnormal(i.p.xz, 1.0);
  let b = (1.0 - far) * 0.22;
  let k = i.p.xz * 1.9;
  let bump = vec3f(vn(k) - vn(k + vec2f(0.35, 0.0)), 0.0, vn(k) - vn(k + vec2f(0.0, 0.35)));
  let n = normalize(n0 + bump * b);
  var alb = ground(i.p, n0);
  // Meadows keep their colour, and gusts still cross the grass, where single blades are too small to draw.
  let sp = textureSampleLevel(smap, lin, (i.p.xz + 0.5) / SIZE, 0.0);
  let green = smoothstep(0.80, 0.9, n0.y) * smoothstep(0.9, 1.6, i.p.y) * (1.0 - smoothstep(16.0, 28.0, i.p.y)) * (1.0 - smoothstep(0.06, 0.25, sp.r)) * (1.0 - smoothstep(0.1, 0.3, sp.g)) * (1.0 - smoothstep(0.1, 0.5, g.skyc.a));
  if (green > 0.01) {
    let m = meadow(i.p.xz); let k = u32(m.y);
    let away = smoothstep(50.0, 220.0, length(i.p - g.cam.xyz));
    let dots = smoothstep(0.45, 0.85, vn(i.p.xz * 1.9) * 0.7 + vn(i.p.xz * 0.6) * 0.3);
    alb = mix(alb, mix(BLOOM[k], BLOOM[min(k + 1u, 5u)], smoothstep(0.7, 1.0, fract(m.y))), m.x * g.leaf2.a * green * away * (0.05 + 0.24 * dots));
    alb *= 1.0 + (wind(i.p.xz) - g.fog.a * 0.65) * 0.32 * green;
  }
  var c = lit(alb, i.p, n, i.pos.xy, 0.0);
  // Soft coloured borders between realms.
  if (g.grass1.a > 0.01 && i.p.y > 0.0) {
    let q = vec2i(i.p.xz);
    let a = i32(textureLoad(smap, clamp(q, vec2i(0), vec2i(1023)), 0).a * 255.0 + 0.5);
    var e = 0.0;
    for (var r = 1; r <= 3; r++) {
      let s = r * 2;
      for (var j = 0; j < 4; j++) {
        let o = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1))[j] * s;
        let bb = i32(textureLoad(smap, clamp(q + o, vec2i(0), vec2i(1023)), 0).a * 255.0 + 0.5);
        if (bb != a) { e = max(e, 1.0 - f32(r - 1) * 0.3); }
      }
    }
    if (a > 0) { c = mix(c, g.realms[a].rgb * (0.25 + g.sunc.rgb * g.sun.w * 0.5), (0.1 + e * 0.6) * g.grass1.a); }
  }
  return vec4f(fogged(c, i.p), 1.0);
}

// ---------------------------------------------------------------- objects
struct OI {
  @location(0) p: vec3f, @location(1) n: vec4f, @location(2) c: vec4f, @location(3) k: vec4u,
  @location(4) ip: vec4f,  // position, yaw
  @location(5) is: vec4f,  // scale, phase
  @location(6) c1: vec4f, @location(7) c2: vec4f, @location(8) c3: vec4f, @location(9) an: u32,
};
struct OV {
  @invariant @builtin(position) pos: vec4f, @location(0) p: vec3f, @location(1) n: vec3f, @location(2) c: vec3f,
  @location(3) @interpolate(flat) m: u32, @location(4) lp: vec3f, @location(5) @interpolate(flat) s: f32,
  @location(6) uv: vec3f, // place on a twig, and which twig
};
const HAIR = array<vec3f, 7>(vec3f(0.62, 0.42, 0.17), vec3f(0.33, 0.17, 0.08), vec3f(0.11, 0.07, 0.05), vec3f(0.48, 0.17, 0.06), vec3f(0.74, 0.58, 0.32), vec3f(0.2, 0.12, 0.07), vec3f(0.72, 0.72, 0.72));

fn rx(p: vec3f, y: f32, z: f32, a: f32) -> vec3f {
  let q = p - vec3f(0.0, y, z); let c = cos(a); let s = sin(a);
  return vec3f(q.x, q.y * c - q.z * s, q.y * s + q.z * c) + vec3f(0.0, y, z);
}
struct Pose { p: vec3f, n: vec3f };
fn part(p: vec3f, n: vec3f, y: f32, z: f32, a: f32) -> Pose { return Pose(rx(p, y, z, a), rx(n, 0.0, 0.0, a)); }

fn pose(p0: vec3f, n0: vec3f, k: u32, an: u32, ph: f32) -> Pose {
  var o = Pose(p0, n0);
  let t = g.cam.w;
  if (k >= 1u && k <= 5u || (k == 0u && an > 0u && an < 20u)) {
    var leg = 0.0; var al = 0.0; var ar = 0.0; var lean = 0.0; var bob = 0.0; var head = 0.0; var drop = 0.0;
    let s = sin(ph); let q = t * 1.0 + ph;
    switch an {
      case 1u: { al = sin(q * 1.3) * 0.05; ar = -al; head = sin(q * 0.7) * 0.08; }                   // stand
      case 2u: { leg = s * 0.62; al = -s * 0.5; ar = s * 0.5; bob = abs(cos(ph)) * 0.035; }            // walk
      case 3u: { let w = sin(q * 2.6); ar = -0.9 + w * 0.5; al = -0.8 + w * 0.4; lean = 0.28 + w * 0.1; }  // hoe
      case 4u: { let w = pow(sin(q * 1.9) * 0.5 + 0.5, 3.0); ar = -2.3 * w - 0.5; al = -2.0 * w - 0.5; lean = 0.25 - w * 0.35; } // chop
      case 5u: { drop = -0.3; leg = 0.0; al = -0.45; ar = -0.45; head = sin(q * 0.6) * 0.1; }          // sit
      case 6u: { ar = -0.55 + sin(q * 0.8) * 0.08; al = -0.6; }                                        // fish
      case 7u: { let w = sin(q * 5.0); al = -2.5 + w * 0.3; ar = -2.5 - w * 0.3; leg = w * 0.6; bob = abs(w) * 0.11; } // dance
      case 8u: { let w = sin(q * 6.0); ar = -1.3 + w * 0.8; al = -0.9; leg = w * 0.25; lean = 0.15 + w * 0.12; } // fight
      case 9u: { let w = sin(q * 2.1) * sin(q * 0.53); ar = -0.5 - w * 0.7; al = -0.2 + w * 0.3; head = w * 0.15; } // talk
      case 10u: { leg = s * 0.5; al = -2.3; ar = -2.3; lean = 0.1; bob = abs(cos(ph)) * 0.03; }        // carry on shoulder
      case 11u: { let w = sin(q * 1.7); drop = -0.3; ar = -0.9 + w * 0.5; al = ar; lean = -w * 0.25; } // row
      case 12u: { leg = s * 0.5; al = -0.75; ar = -0.75; lean = 0.12; }                               // push a cart
      case 14u: { let w = smoothstep(-0.6, 0.3, sin(q * 1.2)); al = -1.5; ar = -1.25 + 0.35 * w; head = 0.05; }  // draw a bow
      case 13u: { drop = 0.0; ar = -0.6; al = -0.6; }                                                 // ride
      default: {}
    }
    if (k == 1u) { o = part(o.p, o.n, 0.46, 0.0, select(leg, -1.45, an == 5u || an == 11u || an == 13u)); }
    if (k == 2u) { o = part(o.p, o.n, 0.46, 0.0, select(-leg, -1.45, an == 5u || an == 11u || an == 13u)); }
    if (an == 13u && k <= 2u && k > 0u) { o.p.x *= 2.2; o.p.y -= 0.0; o = part(o.p, o.n, 0.46, 0.0, 1.1); }
    if (k == 3u) { o = part(o.p, o.n, 0.83, 0.0, al); }
    if (k == 4u) { o = part(o.p, o.n, 0.83, 0.0, ar); }
    if (k == 5u) { o = part(o.p, o.n, 0.9, 0.0, head); }
    if (k == 0u || k >= 3u) { o = part(o.p, o.n, 0.46, 0.0, lean); }
    o.p.y += bob + drop;
  } else if (k == 7u) {
    let a = g.crop.a * 0.17 + ph; let c = cos(a); let s = sin(a);
    let q = o.p.xy - vec2f(0.0, 5.0);
    o.p = vec3f(q.x * c - q.y * s, q.x * s + q.y * c + 5.0, o.p.z);
    o.n = vec3f(o.n.x * c - o.n.y * s, o.n.x * s + o.n.y * c, o.n.z);
  } else if (k >= 10u && k <= 14u) {
    var a = 0.0; let s = sin(ph); let q = sin(ph + 1.57);
    if (an == 21u) { a = select(s, -s, k == 11u || k == 12u) * 0.55; }
    if (an == 22u) { a = select(q, s, k >= 12u) * 0.95; }
    if (an == 26u) { a = select(s, -s, k == 11u || k == 12u) * 0.4; }
    if (an == 25u || an == 35u) { a = select(-1.5, 1.5, k >= 12u); }
    if (k == 14u) { a = 0.0; if (an == 24u) { a = 0.07 * sin(t * 0.8 + ph); } if (an == 26u) { a = 0.42; } if (an == 35u) { a = 0.9; } if (an == 20u) { a = 0.95 * smoothstep(-0.2, 0.4, sin(t * 0.33 + ph * 3.0)); } }
    o = part(o.p, o.n, 0.68 * max(o.p.y, 0.6), select(0.0, 0.25, k == 14u), a);
  } else if (k == 15u || k == 16u) {
    let side = select(1.0, -1.0, k == 16u);
    if (an == 28u || an == 29u || an == 31u) {
      // Folded along the back.
      let x = abs(o.p.x);
      o.p = vec3f(side * (min(x, 0.1) + x * 0.03), o.p.y + 0.02 - x * 0.05, o.p.z * 0.7 - x * 0.32);
      o.n = vec3f(side * 0.8, 0.6, 0.0);
    } else {
      var a = sin(t * 13.0 + ph) * 0.75;
      if (an == 36u) { a = sin(t * 6.5 + ph) * 0.6 + sign(o.p.y) * 0.08; }
      if (an == 27u) { a = 0.13 + 0.05 * sin(t * 1.3 + ph); }
      a *= side;
      let c = cos(a); let s = sin(a);
      o.p = vec3f(o.p.x * c - o.p.y * s, o.p.x * s + o.p.y * c, o.p.z);
    }
  } else if (k == 17u) {
    if (an == 23u || an == 27u || an == 29u || an == 36u) { o.p = vec3f(0.0); }
  } else if (k == 18u) {
    if (an == 31u) { o = part(o.p, o.n, 0.03, 0.1, 1.5 * smoothstep(0.0, 0.5, sin(t * 3.1 + ph))); }
    if (an == 28u || an == 29u) { o.p.y += 0.012 * sin(t * 1.1 + ph); }
  } else if (k == 19u) {
    let w = clamp(0.55 - o.p.z, 0.0, 1.1); // the tail does the work
    if (an == 32u) { o.p.x += sin(t * 9.0 + ph + o.p.z * 5.0) * 0.13 * w * w; }
    if (an == 34u) { o.p.y += 0.04 * max(sin(ph + o.p.z * 4.0), 0.0); }
    if (an == 33u) {
      o.p.y += sin(t * 3.0 + o.p.z * 4.0) * 0.05 * w * w;
      o = part(o.p, o.n, 0.0, 0.0, -ph);
    }
  }
  return o;
}
struct Placed { w: vec3f, n: vec3f };
fn place(i: OI) -> Placed {
  let o = pose(i.p, i.n.xyz, i.k.x, i.an, i.is.w);
  var p = o.p * i.is.xyz;
  let c = cos(i.ip.w); let s = sin(i.ip.w);
  var w = vec3f(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
  let nn = o.n / i.is.xyz;
  let n = normalize(vec3f(nn.x * c + nn.z * s, nn.y, -nn.x * s + nn.z * c) + vec3f(0.0, 1e-5, 0.0));
  let t = g.cam.w; var gust = 0.0;
  if (i.k.x == 6u || i.k.x == 8u) {
    // Trees bring their gust along, worked out once for each tree.
    if (i.is.w > 0.0 && i.k.x == 6u) { gust = i.is.w; } else { gust = wind(i.ip.xz + w.xz * 0.5); }
  }
  if (i.k.x == 6u) {
    let b = max(p.y, 0.0);
    let ph = i.ip.x * 0.31 + i.ip.z * 0.23;
    if (i.k.y == 8u) {
      // Corn bows and springs back.
      let bow = b * gust * (0.42 + 0.1 * sin(t * 4.3 + ph * 7.0));
      w += vec3f(WD.x * bow, -bow * gust * 0.22, WD.y * bow);
    } else {
      // The whole tree leans, its limbs sway, and each twig flutters.
      let lean = min(b * b * 0.0046, 0.4) * gust * (1.0 + 0.35 * sin(t * 1.5 + ph));
      let limb = min(length(p.xz), 2.0) * gust * 0.05;
      w += vec3f(WD.x * lean, 0.0, WD.y * lean) + vec3f(sin(t * 1.9 + ph + p.x * 1.1 + p.y * 0.5), 0.8 * sin(t * 2.3 + ph + p.z * 1.3), cos(t * 1.7 + ph + p.z + p.y * 0.4)) * limb;
      if (i.k.y >= 9u) {
        let tip = f32(i.k.w) / 255.0;
        let q = t * (4.5 + 3.5 * i.n.w) + i.n.w * 60.0 + ph;
        w += (n * sin(q) + vec3f(cos(q * 0.7), 0.0, sin(q * 1.3)) * 0.6) * (0.02 + 0.075 * gust) * tip * select(1.0, 0.45, i.k.y == 10u);
      }
    }
  }
  if (i.k.x == 8u) {
    let d = max(-o.p.z, 0.0);
    w += vec3f(c, 0.0, -s) * sin(t * 5.0 - d * 4.0 + i.ip.x) * d * 0.22 * (0.45 + 0.8 * gust);
    w.y += sin(t * 4.0 - d * 3.0) * d * 0.05;
  }
  return Placed(w + i.ip.xyz, n);
}
@vertex fn vs_obj(i: OI) -> OV {
  let q = place(i);
  var c = i.c.rgb;
  let lv = pow(i.c.rgb, vec3f(2.2));
  let r = h1(floor(i.ip.xz * 7.0));
  switch i.k.y {
    case 1u: { c = lv * pow(i.c1.rgb, vec3f(2.2)); }
    case 2u: { c = lv * pow(i.c2.rgb, vec3f(2.2)); }
    case 3u: { c = lv * pow(i.c3.rgb, vec3f(2.2)); }
    case 4u: { c = lv * HAIR[min(u32(i.c1.a * 255.0 + 0.5), 6u)]; }
    case 5u, 9u, 11u: {
      c = mix(g.leaf1.rgb, g.leaf2.rgb, clamp(r + (i.n.w - 0.5) * 0.5 * f32(i.k.y >= 9u), 0.0, 1.0)) * (0.85 + 0.3 * h1(i.ip.zx));
      if (i.an == 30u) { c = mix(c, pow(i.c1.rgb, vec3f(2.2)) * 0.9, (1.0 - i.c1.a) * select(0.55, step(0.22, fract(i.n.w * 7.3)), i.k.y >= 9u)); }
      c *= lv;
    }
    case 7u, 10u: { c = lv * mix(vec3f(0.035, 0.085, 0.045), vec3f(0.06, 0.125, 0.05), r); }
    case 8u: { c = lv * mix(g.crop.rgb, g.crop.rgb * vec3f(1.15, 0.95, 0.7), r); }
    default: { c = lv; }
  }
  return OV(g.vp * vec4f(q.w, 1.0), q.w, q.n, c, i.k.y | (i.an << 8u), i.p, r, vec3f(vec2f(i.k.zw) / 255.0, i.n.w));
}
struct SO { @builtin(position) pos: vec4f, @location(0) lp: vec3f, @location(1) @interpolate(flat) m: u32, @location(2) @interpolate(flat) s: f32, @location(3) uv: vec3f };
@vertex fn vs_obj_sh(i: OI) -> SO {
  return SO(g.sh[cascade.x] * vec4f(place(i).w, 1.0), i.p, i.k.y, h1(floor(i.ip.xz * 7.0)), vec3f(vec2f(i.k.zw) / 255.0, i.n.w));
}
// Leaves thin out in autumn and are gone in winter.
fn leafless(lp: vec3f, s: f32) -> bool {
  if (g.fog.z > 1.0) { return false; }
  let q = lp * 6.5 + s * 37.0;
  let v = (vn(q.xy + q.z * 0.7) + vn(q.zy * 1.1 + q.x * 0.6 + 9.0)) * 0.5;
  return smoothstep(0.2, 0.8, v) > g.fog.z + (s - 0.5) * 0.25 * step(g.fog.z, 0.99);
}
// A twig: a stem with leaves on either side. Returns distance inside the outline, shade, and across.
fn twig(uv0: vec3f, m: u32, s: f32) -> vec3f {
  var uv = uv0;
  if (m == 11u) { let k = min(floor(uv.xy * 2.0), vec2f(1.0)); uv = vec3f(uv.xy * 2.0 - k, fract(uv.z * 0.5 + 0.5 + k.x * 0.37 + k.y * 0.21)); }
  let x = (uv.x - 0.5) * 2.0; let ax = abs(x); let side = step(0.0, x);
  if (m == 10u) {
    // Fir bough: a tapering fringe of needles.
    let q = uv.y * 9.0 - ax * 2.2 + side * 0.5;
    let len = 0.95 * (1.0 - uv.y * 0.75) * (0.75 + 0.25 * h1(vec2f(floor(q), side + uv.z * 50.0)));
    return vec3f(min(0.36 - abs(fract(q) - 0.5), (len - ax) * 3.0), 0.75 + 0.4 * ax, 0.0);
  }
  let q = uv.y * 4.2 - ax * 1.05 + side * 0.5;
  let cell = floor(q); let f = fract(q) - 0.5;
  let r = h1(vec2f(cell + side * 9.0, floor(uv.z * 91.0) + s * 40.0));
  let len = (0.98 - 0.13 * abs(cell - 1.0)) * (0.8 + 0.2 * r);
  let a = clamp(ax / len, 0.0, 1.0);
  var d = 0.5 * pow(max(sin(3.1416 * pow(a, 0.8)), 0.0), 0.75) - abs(f);
  if (cell < 0.0 || cell > 3.0 || r > g.fog.z + (s - 0.5) * 0.25 * step(g.fog.z, 0.99)) { d = -1.0; }
  let stem = select(-1.0, min((0.045 - ax) * 4.0, (0.85 - uv.y) * 8.0), g.fog.z > 0.3);
  return vec3f(max(d, stem), 0.82 + 0.36 * r - 0.25 * smoothstep(0.07, 0.0, abs(f)), f * (side * 2.0 - 1.0));
}
@fragment fn fs_obj_sh(i: SO) {
  if (i.m == 5u && leafless(i.lp, i.s)) { discard; }
  if (i.m >= 9u && twig(i.uv, i.m, i.s).x < 0.0) { discard; }
}
// Leaves overlap many deep, so a first pass only finds what is in front, and the second lights just that.
struct DV { @invariant @builtin(position) pos: vec4f, @location(0) lp: vec3f, @location(1) @interpolate(flat) m: u32, @location(2) @interpolate(flat) s: f32, @location(3) uv: vec3f };
@vertex fn vs_obj_pre(i: OI) -> DV {
  return DV(g.vp * vec4f(place(i).w, 1.0), i.p, i.k.y, h1(floor(i.ip.xz * 7.0)), vec3f(vec2f(i.k.zw) / 255.0, i.n.w));
}
@fragment fn fs_obj_pre(i: DV) -> @location(0) vec4f {
  let px = select(1.0, 2.0, (i.m & 255u) == 11u) * max(fwidth(i.uv.y) * 4.2, fwidth(i.uv.x) * 2.0) + 1e-4;
  var cover = 1.0;
  if (i.m == 5u && leafless(i.lp, i.s)) { discard; }
  if (i.m >= 9u) {
    // Too small to tell leaves apart: let the twig fade into an even haze of leaves.
    let d = twig(i.uv, i.m, i.s).x;
    cover = mix(clamp(d / px + 0.5, 0.0, 1.0), 0.5 * step(-0.9, d), smoothstep(0.6, 1.6, px));
    if (cover < 0.02) { discard; }
  }
  return vec4f(0.0, 0.0, 0.0, cover);
}
@fragment fn fs_obj(i: OV, @builtin(front_facing) ff: bool) -> @location(0) vec4f {
  let m = i.m & 255u; let an = i.m >> 8u;
  let px = select(1.0, 2.0, (i.m & 255u) == 11u) * max(fwidth(i.uv.y) * 4.2, fwidth(i.uv.x) * 2.0) + 1e-4;
  var n = normalize(i.n);
  var c = i.c;
  var thin = 0.0;
  if (m >= 9u) {
    let w = twig(i.uv, m, i.s);
    thin = 1.0;
    c *= mix(w.y, 1.0, smoothstep(0.4, 1.0, px));
    n = normalize(n + vec3f(w.z, 0.0, -w.z) * 0.7);
  } else if (m == 5u || m == 7u || m == 8u) {
    thin = 1.0;
    let v = vn(i.lp.xz * 5.0 + i.lp.y * 4.0);
    c *= 0.72 + 0.56 * v;
    n = normalize(n + (vec3f(vn(i.lp.yz * 6.0), vn(i.lp.xz * 6.0 + 9.0), vn(i.lp.xy * 6.0 + 5.0)) - 0.5) * 0.9);
  } else if (an == 40u) {
    // Buildings: straw or shingle texture on roofs, limewash on walls.
    if (m == 2u) { c *= 0.75 + 0.45 * vn(vec2f(i.lp.x * 9.0, i.lp.y * 2.4 + i.lp.z)) - 0.12 * step(0.86, fract(i.lp.y * 2.6)); }
    if (m == 1u) { c *= 0.86 + 0.2 * vn(i.lp.xy * 2.5 + i.lp.z * 2.0) - 0.22 * (1.0 - smoothstep(0.0, 0.9, i.lp.y)); }
  }
  if (an == 30u || an >= 40u || thin > 0.0) { // snow settles on things, not on animals
    let sn = smoothstep(0.3, 0.75, n.y + (vn(i.p.xz * 1.7) - 0.5) * 0.5) * smoothstep(0.2, 0.8, g.skyc.a);
    if (m != 8u) { c = mix(c, vec3f(0.82, 0.87, 0.94), sn * select(0.93, 0.7, m == 7u || m == 10u)); }
  }
  if (m == 6u) {
    let on = smoothstep(0.35, 0.8, g.sunc.a) * step(0.25, fract(i.s * 7.7 + floor(g.cam.w * 0.01 + i.s * 5.0) * 0.37));
    let l = lit(vec3f(0.10, 0.12, 0.15), i.p, n, i.pos.xy, 0.0);
    return vec4f(fogged(l + c * on * 2.6 + c * step(0.99, 1.0 - i.c.b * 8.0) * 0.6, i.p), 1.0);
  }
  return vec4f(fogged(lit(c, i.p, n, i.pos.xy, thin), i.p), 1.0);
}

// ---------------------------------------------------------------- grass
// A compute pass decides every frame which tufts and flowers are in view and writes them to a list.
struct Tuft { p: vec3f, h: f32, col: u32, n: u32, wind: u32, wide: f32 };
struct Args { verts: u32, count: atomic<u32>, v0: u32, i0: u32 };
@group(1) @binding(3) var<storage, read_write> sown: array<Tuft>;
@group(1) @binding(4) var<storage, read_write> args: array<Args, 5>;
@group(2) @binding(0) var<storage, read> tufts: array<Tuft>;
const PLOT = 262144u;

@compute @workgroup_size(8, 8, 1) fn cs_sow(@builtin(global_invocation_id) id: vec3u) {
  let ring = id.z; let scale = f32(1u << ring);
  let st = 0.16 * scale; let reach = 36.0 * scale;
  // Cells are fixed to the land, so nothing crawls when the view moves.
  let cell = floor(g.cam.xz / st) + vec2f(id.xy) - 256.0;
  let r1 = h1(cell + scale * 17.0); let r2 = h1(cell + 71.7); let r3 = h1(cell + 133.1);
  // Lighter drawing leaves out more than half of the tufts and makes the rest a little wider.
  let thin = g.screen.z > 0.5;
  if (thin && h1(cell + 211.9) > 0.45) { return; }
  let q = (cell + vec2f(r1, r2)) * st;
  if (any(q < vec2f(2.0)) || any(q > vec2f(SIZE - 3.0))) { return; }
  let y = height(q);
  if (y < 0.75 || y > 34.0) { return; }
  let p = vec3f(q.x, y, q.y);
  let d = length(p - g.cam.xyz);
  if (d > reach) { return; }
  let clip = g.vp * vec4f(p, 1.0);
  let edge = clip.w * 1.02 + 0.8;
  if (clip.w < 0.1 || abs(clip.x) > edge * 1.2 || abs(clip.y) > edge + 1.5) { return; }
  // Each ring hands over to the next, coarser one.
  var fade = 1.0 - smoothstep(select(0.76, 0.5, ring == select(4u, 3u, thin)), 1.0, d / reach);
  if (ring > 0u) { fade *= smoothstep(0.7, 0.95, d / reach * 2.0); }
  let sp = textureSampleLevel(smap, lin, (q + 0.5) / SIZE, 0.0);
  let n = gnormal(q, 1.0);
  let grow = smoothstep(0.72, 0.84, n.y) * smoothstep(0.75, 1.4, y) * (1.0 - smoothstep(0.06, 0.32, sp.r)) * (1.0 - smoothstep(0.08, 0.28, sp.g)) * (1.0 - smoothstep(20.0, 34.0, y));
  let m = meadow(q);
  let tall = smoothstep(0.42, 0.66, fb(q * 0.035 + 7.0)) * (1.0 - smoothstep(0.0, 0.05, sp.r));
  var h = (0.11 + 0.13 * r3 + (0.2 + 0.22 * r3) * max(tall, m.x * 0.6)) * grow * (1.0 - 0.75 * g.skyc.a) * sqrt(sqrt(scale));
  if (h * fade < 0.025) { return; }
  let flower = r2 < select(0.42, 0.3, ring == 0u) * m.x * g.leaf2.a + 0.004 * g.leaf2.a && grow > 0.7 && g.skyc.a < 0.3;
  var kind = 0.0;
  var col = ground(p, n);
  let gust = wind(q);
  if (flower) {
    // Mostly the flower of this patch, with a few strays.
    let k = u32(m.y + (h1(cell + 9.3) - 0.5) * 1.6 + 6.0) % 6u;
    kind = f32(k + 1u);
    col = BLOOM[k] * (0.8 + 0.35 * r3);
    h = min(h * 1.12 + 0.05, 0.8);
  } else {
    // Seed heads and dry blades turn tall grass a little golden.
    col = mix(col, col * vec3f(1.45, 1.12, 0.8), tall * r3 * 0.7) * (0.9 + 0.25 * r1);
  }
  let at = ring * PLOT + atomicAdd(&args[ring].count, 1u);
  sown[at] = Tuft(p, h * fade, pack4x8unorm(vec4f(sqrt(clamp(col, vec3f(0.0), vec3f(1.0))), r1)), pack4x8snorm(vec4f(n, kind / 7.0)), pack2x16float(vec2f(gust, r3 * 6.283)), select(scale, min(scale, 3.5), flower) * mix(0.6, 1.0, fade) * select(1.0, 1.4, thin && !flower));
}

struct GV { @builtin(position) pos: vec4f, @location(0) p: vec3f, @location(1) n: vec3f, @location(2) c: vec3f };
@vertex fn vs_grass(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GV {
  let b = tufts[ii];
  let fine = ii < PLOT * select(3u, 2u, g.screen.z > 0.5);
  let cs = unpack4x8unorm(b.col); let nk = unpack4x8snorm(b.n); let wi = unpack2x16float(b.wind);
  let base = cs.rgb * cs.rgb; let r = cs.a; let kind = nk.w * 7.0;
  let t = g.cam.w;
  // Lean with the gust, plus a quick shiver of its own.
  let push = wi.x * 0.75 + 0.10 * sin(t * (3.2 + r * 2.0) + wi.y) * (0.3 + wi.x);
  let blow = vec3f(WD.x, 0.0, WD.y) * push;
  var p = b.p; var c = base; var n = normalize(nk.xyz + vec3f(0, 1, 0));
  if (kind < 0.5) {
    let per = select(3u, 9u, fine);
    let k = vi / per; let j = vi % per;
    let corner_ = select(array<u32, 9>(0, 1, 4, 0, 0, 0, 0, 0, 0)[j], array<u32, 9>(0, 1, 2, 2, 1, 3, 2, 3, 4)[j], fine);
    let up = array<f32, 5>(0.0, 0.0, 0.55, 0.55, 1.0)[corner_];
    let across = array<f32, 5>(-1.0, 1.0, -0.72, 0.72, 0.0)[corner_];
    let a = r * 6.283 + f32(k) * 2.2; let h = b.h * (1.0 - 0.17 * f32(k));
    let dir = vec3f(cos(a), 0.0, sin(a));
    let bow = up * up * h;
    p += dir * 0.05 * f32(k) * b.wide + vec3f(-dir.z, 0.0, dir.x) * across * 0.017 * b.wide * (0.7 + r * 0.6);
    p += vec3f(0, 1, 0) * h * up + dir * bow * 0.42 + blow * bow;
    p.y -= bow * min(push * push * 0.35, 0.5);
    // Dark at the root; bent blades show their paler side.
    c *= mix(0.62, 1.22 + 0.34 * wi.x, up);
    n = normalize(n + dir * 0.35 * up);
  } else {
    let k = u32(kind - 0.5);
    let head = b.p + vec3f(0, 1, 0) * b.h * (1.0 - min(push * push * 0.2, 0.3)) + blow * b.h * 0.8;
    let face = normalize(vec3f(cos(wi.y) * 0.35, 1.0, sin(wi.y) * 0.35) + blow * 0.6);
    let e1 = normalize(cross(face, vec3f(0.0, 0.1, 1.0))); let e2 = cross(face, e1);
    let size = b.wide * array<f32, 6>(0.05, 0.075, 0.062, 0.055, 0.06, 0.05)[k] * (0.85 + 0.3 * r);
    n = face;
    if (ii >= PLOT) {
      // Further off, a scatter of small blooms instead of one with petals.
      let j = f32(vi / 3u); let a = h1(vec2f(r * 90.0, j)) * 6.283 + wi.y; let o = sqrt(h1(vec2f(j + 3.0, r * 70.0))) * 0.16 * b.wide;
      let u = array<vec2f, 3>(vec2f(-1.0, -0.7), vec2f(1.0, -0.7), vec2f(0.0, 1.1))[vi % 3u];
      p = head + vec3f(cos(a) * o, -b.h * 0.3 * h1(vec2f(j, r * 50.0)), sin(a) * o) + (e1 * u.x + e2 * u.y) * size / b.wide * (0.75 + 0.2 * b.wide);
    } else if (vi < 6u) {
      let u = array<vec2f, 6>(vec2f(-1, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1))[vi];
      p = mix(b.p, head, u.y) + e1 * u.x * 0.009 * b.wide;
      c = vec3f(0.10, 0.2, 0.04);
    } else if (vi < 21u) {
      let j = vi - 6u; let a = (f32(j / 3u) + f32(array<i32, 3>(0, -1, 1)[j % 3u]) * 0.44) * 1.2566 + wi.y;
      let out = f32(j % 3u != 0u);
      p = head + (e1 * cos(a) + e2 * sin(a)) * size * out + face * size * 0.28 * out;
      c = base * mix(0.6, 1.1, out);
    } else {
      let u = corner(vi - 21u);
      p = head + (e1 * u.x + e2 * u.y) * size * 0.26 + face * size * 0.2;
      c = select(vec3f(0.8, 0.52, 0.06), vec3f(0.05, 0.03, 0.03), k == 1u);
    }
  }
  return GV(g.vp * vec4f(p, 1.0), p, n, c);
}
@fragment fn fs_grass(i: GV) -> @location(0) vec4f {
  return vec4f(fogged(lit(i.c, i.p, normalize(i.n), i.pos.xy, 0.4), i.p), 1.0);
}

// ---------------------------------------------------------------- water
struct WV { @builtin(position) pos: vec4f, @location(0) p: vec3f, @location(1) f: vec3f };
@vertex fn vs_water(@location(0) p: vec3f, @location(1) f: vec3f) -> WV { return WV(g.vp * vec4f(p, 1.0), p, f); }
@fragment fn fs_water(i: WV) -> @location(0) vec4f {
  let t = g.cam.w;
  let river = i.f.z;
  let inmap = all(i.p.xz > vec2f(1.0)) && all(i.p.xz < vec2f(1022.0));
  let bed = select(-16.0, height(i.p.xz), inmap);
  let depth = i.p.y - bed;
  if (depth < 0.0) { discard; }
  let dist = length(i.p - g.cam.xyz);
  let q = i.p.xz; let fl = i.f.xy * t * 1.4 * river;
  let a = q * 0.55 - fl * 0.55 + vec2f(t * 0.35, t * 0.12) * (1.0 - river);
  let b = q * 1.7 - fl * 1.7 - vec2f(t * 0.25, -t * 0.4) * (1.0 - river);
  let e = 0.3;
  let c0 = vn(a) + 0.45 * vn(b);
  let dx = vn(a + vec2f(e, 0)) + 0.45 * vn(b + vec2f(e, 0)) - c0;
  let dz = vn(a + vec2f(0, e)) + 0.45 * vn(b + vec2f(0, e)) - c0;
  let calm = 0.55 / (1.0 + dist * 0.006) * (0.6 + g.ambg.a * 0.7);
  let n = normalize(vec3f(-dx * calm, 1.0, -dz * calm));
  let v = normalize(g.cam.xyz - i.p);
  let fr = 0.03 + 0.9 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
  let sh = shade_at(i.p, vec3f(0, 1, 0), i.pos.xy) * cloudshade(i.p);
  let light = g.sunc.rgb * g.sun.w * sh * 0.75 + g.skyc.rgb * 0.8 + g.horc.rgb * 0.3;
  let k = 1.0 - exp(-depth * mix(0.42, 0.9, river));
  var c = mix(vec3f(0.10, 0.34, 0.33), vec3f(0.012, 0.075, 0.13), k) * light;
  let r = reflect(-v, n);
  c = mix(c, sky(vec3f(r.x, abs(r.y), r.z)), fr);
  let sp = pow(max(dot(r, g.sun.xyz), 0.0), 220.0);
  c += g.sunc.rgb * g.sun.w * sp * sh * 2.2 * (1.0 - g.ambg.a * 0.7);
  // Surf: lines of foam rolling towards the shore.
  let wav = sin(depth * 5.0 - t * 1.1 + vn(q * 0.35) * 5.0);
  var foam = smoothstep(0.55, 0.0, depth) * smoothstep(0.1, 0.9, wav + 0.4) * (0.4 + 0.8 * vn(q * 2.2 + t * 0.3)) * (1.0 - river);
  foam += river * smoothstep(0.62, 0.95, vn(q * 1.4 - i.f.xy * t * 2.2)) * smoothstep(0.03, 0.10, length(i.f.xy) - 0.9) * 0.6;
  c = mix(c, vec3f(0.85, 0.9, 0.92) * light, clamp(foam, 0.0, 0.85));
  c += lamps(i.p, n) * 0.12 * g.sunc.a;
  c = mix(c, vec3f(0.62, 0.72, 0.8) * light, river * smoothstep(0.6, 0.95, g.skyc.a) * 0.55);
  let al = clamp(smoothstep(0.0, 0.28, depth) * (0.62 + 0.38 * k) + foam, 0.0, 1.0);
  return vec4f(fogged(c, i.p), al);
}

// ---------------------------------------------------------------- sky
struct SV { @builtin(position) pos: vec4f, @location(0) ndc: vec2f };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> SV {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
  return SV(vec4f(p, 0.0, 1.0), p);
}
@fragment fn fs_sky(i: SV) -> @location(0) vec4f {
  let w = g.ivp * vec4f(i.ndc, 0.5, 1.0);
  let d = normalize(w.xyz / w.w - g.cam.xyz);
  var c = sky(d);
  if (d.y > 0.0) {
    let st = d.xz / (d.y + 0.35) * 190.0;
    let s = h1(floor(st));
    c += vec3f(0.8, 0.85, 1.0) * step(0.9965, s) * g.sunc.a * (1.0 - g.ambg.a) * (0.5 + 0.5 * sin(g.cam.w * 2.0 + s * 900.0)) * smoothstep(0.02, 0.2, d.y);
    let q = d.xz / (d.y + 0.12) * 1.5 + g.cam.w * vec2f(0.006, 0.003);
    let k = g.ambg.a; let n = fb(q) ;
    let cl = smoothstep(0.66 - k * 0.5, 0.95 - k * 0.3, n) * smoothstep(0.0, 0.12, d.y);
    c = mix(c, (g.sunc.rgb * g.sun.w * 0.42 + g.horc.rgb * 0.8) * (1.15 - 0.5 * n * k), cl * 0.85);
  }
  c += g.sunc.rgb * g.sun.w * smoothstep(0.9994, 0.9997, dot(d, g.sun.xyz)) * 7.0 * (1.0 - g.ambg.a);
  return vec4f(c, 1.0);
}

// ---------------------------------------------------------------- smoke, fire, weather
struct PV { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) c: vec4f, @location(2) p: vec3f };
fn corner(i: u32) -> vec2f { return array<vec2f, 6>(vec2f(-1, -1), vec2f(1, -1), vec2f(1, 1), vec2f(-1, -1), vec2f(1, 1), vec2f(-1, 1))[i]; }
@vertex fn vs_puff(@builtin(vertex_index) vi: u32, @location(0) e: vec4f, @location(1) k: vec4f) -> PV {
  // e: position, kind   k: strength, seed, size, -
  let n = f32(vi / 6u); let q = corner(vi % 6u);
  let t = g.cam.w; var p = e.xyz; var s = 0.0; var c = vec4f(0.0);
  let r = h1(vec2f(n * 7.3, k.y)); let r2 = h1(vec2f(k.y, n * 3.1 + 9.0));
  let right = normalize(vec3f(g.vp[0].x, g.vp[1].x, g.vp[2].x)); let up = normalize(vec3f(g.vp[0].y, g.vp[1].y, g.vp[2].y));
  if (e.w < 0.5) {
    let f = fract(t * 0.075 + n / 14.0 + k.y);
    let gust = 0.35 + g.fog.a * 0.9;
    p += vec3f(f * f * 5.0 * gust + (r - 0.5) * f * 1.2, f * 6.5, f * f * 2.5 * gust + (r2 - 0.5) * f * 1.2) * k.z;
    s = (0.16 + f * 1.15) * k.z;
    let l = g.sunc.rgb * g.sun.w * 0.5 + g.skyc.rgb * 0.6 + g.horc.rgb * 0.4;
    c = vec4f(vec3f(0.62, 0.62, 0.64) * l, smoothstep(0.0, 0.1, f) * pow(1.0 - f, 1.6) * 0.42 * k.x);
  } else if (e.w < 1.5) {
    let f = fract(t * (0.9 + r * 0.5) + r2);
    p += vec3f((r - 0.5) * 0.9 * (1.0 - f * 0.8), 0.15 + f * 1.8, (r2 - 0.5) * 0.9 * (1.0 - f * 0.8)) * k.z;
    s = (0.42 * (1.0 - f) + 0.06) * k.z;
    c = vec4f(mix(vec3f(3.8, 1.9, 0.5), vec3f(2.2, 0.35, 0.05), f) * k.x, (1.0 - f) * 0.75);
  } else if (e.w > 4.5) {
    // A splash, or a whale's breath: k.w is how far along it is.
    let f = k.w; let a = r * 6.283 + n; let tall = select(1.0, 4.5, e.w > 5.5);
    let ring = n >= 8.0 && tall < 2.0;
    if (ring) {
      let b = n * 1.047;
      p += vec3f(cos(b), 0.0, sin(b)) * (0.2 + f * 1.1) * k.z + vec3f(0.0, 0.03, 0.0);
      s = (0.10 + 0.12 * f) * k.z;
    } else {
      p += vec3f(cos(a) * r2 * f * 0.8, (2.6 * f - 2.7 * f * f) * (0.35 + 0.65 * r) * tall * 0.6, sin(a) * r2 * f * 0.8) * k.z;
      s = select(0.05, 0.16, tall > 2.0) * (1.0 + f) * k.z;
    }
    let l = g.sunc.rgb * g.sun.w * 0.6 + g.skyc.rgb * 0.7 + g.horc.rgb * 0.4;
    c = vec4f(vec3f(0.85, 0.92, 0.95) * l, (1.0 - f) * select(0.8, 0.3, ring) * k.x);
  } else if (e.w > 2.5) {
    // Leaves and petals let go of the crown, tumble downwind and settle.
    let f = fract(t * (0.07 + 0.05 * r) + r2 + n * 0.071);
    let a = r * 6.283 + n; let out = 0.32 * k.z * sqrt(r2);
    let y0 = k.z * (0.65 + 0.35 * r);
    let x = WD * f * (4.0 + 11.0 * g.fog.a) + vec2f(cos(a), sin(a)) * out + vec2f(sin(t * 1.9 + n * 2.0), cos(t * 1.6 + n * 3.0)) * 0.45 * f;
    let gy = height(e.xz + x) + 0.05;
    p = vec3f(e.x + x.x, max(e.y + y0 * (1.0 - f * 1.25) + sin(t * 2.4 + n) * 0.15, gy), e.z + x.y);
    s = select(0.1, 0.06, e.w > 3.5);
    let l = g.sunc.rgb * g.sun.w * 0.6 + g.skyc.rgb * 0.6 + g.horc.rgb * 0.3;
    c = vec4f(select(mix(g.leaf1.rgb, g.leaf2.rgb, r) * 1.2, vec3f(0.92, 0.72, 0.76), e.w > 3.5) * l, smoothstep(0.0, 0.05, f) * (1.0 - smoothstep(0.88, 1.0, f)));
    let turn = t * (2.0 + 3.0 * r) + n; // seen edge-on now and then
    p += (right * cos(turn) + up * sin(turn)) * q.x * s + (up * cos(turn) - right * sin(turn)) * q.y * s * (0.25 + 0.4 * abs(sin(turn * 0.7)));
    return PV(g.vp * vec4f(p, 1.0), q * 0.75, c, p);
  } else {
    let f = fract(t * 0.35 + r);
    p += vec3f((r - 0.5) * 1.5 + sin(t * 2.0 + r * 40.0) * 0.4 * f, 0.6 + f * 5.0, (r2 - 0.5) * 1.5 + cos(t * 1.7 + r * 30.0) * 0.4 * f) * k.z;
    s = 0.035 * k.z;
    c = vec4f(vec3f(4.0, 1.7, 0.4) * k.x, 1.0 - f);
  }
  p += (right * q.x + up * q.y) * s;
  return PV(g.vp * vec4f(p, 1.0), q, c, p);
}
@fragment fn fs_puff(i: PV) -> @location(0) vec4f {
  let a = smoothstep(1.0, 0.15, length(i.uv)) * i.c.a;
  return vec4f(i.c.rgb, a);
}
@vertex fn vs_weather(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PV {
  let q = corner(vi % 6u); let t = g.cam.w; let i = f32(ii);
  let box_ = clamp(g.focus.w * 0.9, 24.0, 110.0);
  let snow = g.misc.w > 1.5;
  let r = vec3f(h1(vec2f(i, 1.3)), h1(vec2f(i, 5.7)), h1(vec2f(i, 9.1)));
  let sp = select(26.0, 2.4, snow) * (0.8 + 0.4 * r.x);
  let mid = mix(g.cam.xyz, g.focus.xyz, 0.55);
  var o = r * box_ * 2.0 + vec3f(t * select(3.0, 1.1, snow) + select(0.0, sin(t * 0.8 + i) * 0.8, snow), -t * sp, t * 0.6);
  o = (fract((o - mid) / (box_ * 2.0)) - 0.5) * box_ * 2.0;
  let c = mid + o;
  let right = normalize(vec3f(g.vp[0].x, g.vp[1].x, g.vp[2].x));
  let scale = box_ / 40.0;
  let up = select(vec3f(-0.1, 1.0, 0.0) * 0.55, normalize(vec3f(g.vp[0].y, g.vp[1].y, g.vp[2].y)) * 0.05, snow) * scale;
  let p = c + right * q.x * select(0.009, 0.05, snow) * scale + up * q.y;
  let l = g.sunc.rgb * g.sun.w * 0.5 + g.skyc.rgb + g.horc.rgb * 0.5;
  return PV(g.vp * vec4f(p, 1.0), select(vec2f(q.x * 0.6, q.y * 0.6), q, snow), vec4f(l * 0.9, select(0.17, 0.75, snow) * g.horc.a), p);
}
