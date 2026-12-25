@group(0) @binding(0) var a: texture_2d<f32>;
@group(0) @binding(1) var b: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return V(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}
fn box4(uv: vec2f, k: f32) -> vec3f {
  let o = k / vec2f(textureDimensions(a));
  return (textureSample(a, s, uv + o * vec2f(-1, -1)).rgb + textureSample(a, s, uv + o * vec2f(1, -1)).rgb
        + textureSample(a, s, uv + o * vec2f(-1, 1)).rgb + textureSample(a, s, uv + o * vec2f(1, 1)).rgb) * 0.25;
}
@fragment fn fs_bright(i: V) -> @location(0) vec4f {
  let c = min(box4(i.uv, 1.0), vec3f(12.0));
  let l = max(c.r, max(c.g, c.b));
  return vec4f(c * smoothstep(0.85, 1.9, l) + c * 0.02, 1.0);
}
@fragment fn fs_down(i: V) -> @location(0) vec4f { return vec4f(box4(i.uv, 1.0), 1.0); }
@fragment fn fs_up(i: V) -> @location(0) vec4f { return vec4f(box4(i.uv, 1.5) * 0.85, 1.0); }
fn film(x0: vec3f) -> vec3f {
  let x = x0 * 0.92;
  return clamp((x * (2.4 * x + 0.05)) / (x * (2.2 * x + 0.62) + 0.13), vec3f(0.0), vec3f(1.0));
}
// Catmull-Rom in nine reads: keeps edges crisp when the scenery is drawn smaller than the screen.
fn enlarge(uv: vec2f) -> vec3f {
  let size = vec2f(textureDimensions(a)); let p = uv * size;
  let c = floor(p - 0.5) + 0.5; let f = p - c;
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f)); let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f)); let w3 = f * f * (-0.5 + 0.5 * f);
  let w12 = w1 + w2;
  var at = array<vec2f, 3>((c - 1.0) / size, (c + w2 / w12) / size, (c + 2.0) / size);
  var w = array<vec2f, 3>(w0, w12, w3);
  var sum = vec3f(0.0); var lo = vec3f(1e6); var hi = vec3f(0.0);
  for (var y = 0; y < 3; y++) { for (var x = 0; x < 3; x++) {
    // Squeeze bright spots so that they do not ring.
    let t = textureSampleLevel(a, s, vec2f(at[x].x, at[y].y), 0.0).rgb; let v = t / (1.0 + t);
    sum += v * w[x].x * w[y].y; lo = min(lo, v); hi = max(hi, v);
  } }
  sum = clamp(sum, lo, min(hi, vec3f(0.999)));
  return sum / (1.0 - sum);
}
@fragment fn fs_final(i: V) -> @location(0) vec4f {
  // How many pixels of scenery there are to one of the screen.
  let k = fwidth(i.uv.x) * f32(textureDimensions(a).x);
  var c = textureSampleLevel(a, s, i.uv, 0.0).rgb;
  if (k < 0.995) { c = enlarge(i.uv); }
  c += textureSampleLevel(b, s, i.uv, 0.0).rgb * 0.30;
  let q = (i.uv - 0.5) * vec2f(0.75, 1.0);
  c *= 1.0 - dot(q, q) * 0.42;
  c = film(c);
  let l = dot(c, vec3f(0.3, 0.59, 0.11));
  c = mix(vec3f(l), c, 1.1);
  c = pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.2));
  let n = fract(sin(dot(i.pos.xy, vec2f(12.9898, 78.233))) * 43758.5453);
  return vec4f(c + (n - 0.5) / 255.0, 1.0);
}
