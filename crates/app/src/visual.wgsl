// The animated background. One full-screen triangle; everything happens in
// the fragment shader.

struct Uniforms {
    rect: vec4<f32>,       // x, y, width, height in physical pixels
    params: vec4<f32>,     // time, mode, sound level, timer progress
    extra: vec4<f32>,      // 1 if the target expects linear colour, running, 0, 0
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    background: vec4<f32>,
    bands: array<vec4<f32>, 4>,
}

@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

// Integer hashing gives the same value for a grid point however it is
// reached. Float hashes can differ by a hair between neighbouring cells on
// some GPUs, which shows up as hard-edged blocks.
fn hash(cell: vec2<i32>) -> f32 {
    let c = bitcast<vec2<u32>>(cell);
    var n = c.x * 1597334677u ^ c.y * 3812015801u;
    n = (n ^ (n >> 16u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n = n ^ (n >> 16u);
    return f32(n >> 8u) / 16777216.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2<i32>(1, 0)), s.x),
        mix(hash(cell + vec2<i32>(0, 1)), hash(cell + vec2<i32>(1, 1)), s.x),
        s.y,
    );
}

fn fbm(p: vec2<f32>) -> f32 {
    var value = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        value += amplitude * noise(q);
        q = q * 2.03 + vec2<f32>(17.1, 9.2);
        amplitude *= 0.5;
    }
    return value;
}

fn band(index: i32) -> f32 {
    let i = clamp(index, 0, 15);
    return u.bands[i / 4][i % 4];
}

// Soft drifting clouds of the two phase colours.
fn aurora(p: vec2<f32>, t: f32, level: f32) -> vec3<f32> {
    let bass = (band(0) + band(1) + band(2)) / 3.0;
    let drift = vec2<f32>(t * 0.035, -t * 0.02);
    let warp = vec2<f32>(fbm(p * 1.3 + drift), fbm(p * 1.3 - drift + 5.2));
    let field = fbm(p * 1.1 + warp * (1.4 + bass * 0.8) + drift * 2.0);
    let glow_a = smoothstep(0.35, 0.85, field) * (0.55 + level * 0.35);
    let glow_b = smoothstep(0.30, 0.80, fbm(p * 0.9 - warp * 1.2 + 9.0)) * (0.40 + bass * 0.35);
    return u.color_a.rgb * glow_a + u.color_b.rgb * glow_b;
}

// Rings spreading out from behind the clock, one per group of bands.
fn rings(p: vec2<f32>, t: f32, level: f32) -> vec3<f32> {
    let r = length(p);
    var color = vec3<f32>(0.0);
    for (var i = 0; i < 6; i++) {
        let energy = band(i * 2 + 1);
        let radius = 0.36 + f32(i) * 0.13 + energy * 0.05 + sin(t * 0.4 + f32(i)) * 0.01;
        let width = 0.004 + energy * 0.018;
        let line = smoothstep(width, 0.0, abs(r - radius));
        let tint = mix(u.color_a.rgb, u.color_b.rgb, f32(i) / 5.0);
        color += tint * line * (0.10 + energy * 0.55);
    }
    let halo = exp(-r * 3.2) * (0.10 + level * 0.25);
    return color + u.color_a.rgb * halo;
}

// Bars standing around the clock like a circular equaliser.
fn bars(p: vec2<f32>, t: f32, level: f32) -> vec3<f32> {
    let r = length(p);
    let angle = atan2(p.x, -p.y);
    let turn = fract(angle / 6.2831853 + 0.5);
    // Mirror left and right so bass sits at the bottom and treble at the top.
    let position = abs(turn * 2.0 - 1.0) * 15.99;
    let index = i32(position);
    let energy = band(index);
    let spokes = 64.0;
    let spoke = abs(fract(turn * spokes) - 0.5);
    let inner = 0.44;
    let outer = inner + 0.02 + energy * 0.30;
    let along = smoothstep(inner - 0.004, inner, r) * smoothstep(outer, outer - 0.01, r);
    let across = smoothstep(0.32, 0.22, spoke);
    let tint = mix(u.color_a.rgb, u.color_b.rgb, position / 16.0);
    let halo = exp(-r * 3.0) * (0.08 + level * 0.22);
    return tint * along * across * (0.25 + energy * 0.6) + u.color_b.rgb * halo;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = position.xy - u.rect.xy;
    let uv = pixel / u.rect.zw;
    // Centre on the clock, which sits a little above the middle of the window.
    let centre = vec2<f32>(0.5, 0.36);
    let scale = min(u.rect.z, u.rect.w * 0.72);
    let p = (uv - centre) * u.rect.zw / scale;

    let t = u.params.x;
    let mode = i32(u.params.y);
    let level = u.params.z;

    var glow = vec3<f32>(0.0);
    if mode == 0 {
        glow = aurora(p, t, level);
    } else if mode == 1 {
        glow = rings(p, t, level) + aurora(p, t, level) * 0.35;
    } else {
        glow = bars(p, t, level) + aurora(p, t, level) * 0.35;
    }

    var color = u.background.rgb + glow * u.background.a;

    // Darken the edges a little and add fine grain, like old film.
    let vignette = smoothstep(1.25, 0.25, length((uv - 0.5) * vec2<f32>(1.0, 1.15)));
    color *= mix(0.80, 1.0, vignette);
    let grain = hash(vec2<i32>(pixel) + vec2<i32>(i32(t * 24.0) * 37, i32(t * 24.0) * 91)) - 0.5;
    color += grain * 0.016;

    color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    if u.extra.x > 0.5 {
        color = to_linear(color);
    }
    return vec4<f32>(color, 1.0);
}
