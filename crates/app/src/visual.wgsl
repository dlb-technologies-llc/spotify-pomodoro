// The animated background. One full-screen triangle; everything happens in
// the fragment shader.

struct Uniforms {
    rect: vec4<f32>,       // x, y, width, height in physical pixels
    params: vec4<f32>,     // time, mode, sound level, timer progress
    extra: vec4<f32>,      // 1 if the target expects linear colour, 1 on a light background, 0, 0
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
// reached. It is only used to scatter stars, which never move, so nothing
// here can flicker.
fn hash(cell: vec2<i32>) -> f32 {
    let c = bitcast<vec2<u32>>(cell);
    var n = c.x * 1597334677u ^ c.y * 3812015801u;
    n = (n ^ (n >> 16u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n = n ^ (n >> 16u);
    return f32(n >> 8u) / 16777216.0;
}

fn band(index: i32) -> f32 {
    let i = clamp(index, 0, 15);
    return u.bands[i / 4][i % 4];
}

// A soft round glow centred on `centre`.
fn blob(p: vec2<f32>, centre: vec2<f32>, radius: f32) -> f32 {
    let d = p - centre;
    return exp(-dot(d, d) / (radius * radius));
}

// Aurora: three large glows of the two phase colours wandering slowly past
// each other. Made only of smooth curves, so it cannot shimmer.
fn aurora(p: vec2<f32>, t: f32, level: f32) -> vec3<f32> {
    let one = vec2<f32>(sin(t * 0.11) * 0.55, cos(t * 0.09) * 0.45 - 0.10);
    let two = vec2<f32>(cos(t * 0.07 + 2.0) * 0.60, sin(t * 0.10 + 1.0) * 0.55 + 0.25);
    let three = vec2<f32>(sin(t * 0.05 + 4.0) * 0.50, cos(t * 0.06 + 3.0) * 0.60 + 0.10);
    let warm = blob(p, one, 0.80) * 0.44 + blob(p, three, 0.62) * 0.24;
    let cool = blob(p, two, 0.85) * 0.42;
    return (u.color_a.rgb * warm + u.color_b.rgb * cool) * (0.92 + level * 0.20);
}

// Waves: three soft swells along the lower half, sliding past each other.
fn waves(uv: vec2<f32>, t: f32, level: f32) -> vec3<f32> {
    var color = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let n = f32(i);
        let crest = 0.58 + n * 0.12
            + sin(uv.x * (3.0 + n * 1.3) + t * (0.16 + n * 0.06) + n * 2.1) * (0.034 + level * 0.012)
            + sin(uv.x * (7.0 + n) - t * 0.10 + n) * 0.010;
        let body = smoothstep(crest - 0.006, crest + 0.006, uv.y);
        color += mix(u.color_a.rgb, u.color_b.rgb, n / 2.0) * body * 0.17;
    }
    return color;
}

// Ripples: wide soft rings easing outward from the clock.
fn ripples(p: vec2<f32>, t: f32, level: f32) -> vec3<f32> {
    let r = length(p);
    let wave = 0.5 + 0.5 * sin(r * 30.0 - t * 0.7);
    let line = wave * wave * wave;
    // Nothing inside the clock, and fading towards the corners.
    let reach = smoothstep(0.50, 0.70, r) * exp(-r * 0.8);
    let tint = mix(u.color_a.rgb, u.color_b.rgb, 0.5 + 0.5 * sin(r * 2.4 - t * 0.15));
    return tint * line * reach * (0.55 + level * 0.30);
}

// Stars: a still night sky. Each star breathes slowly at its own pace.
fn stars(pixel: vec2<f32>, t: f32) -> vec3<f32> {
    let grid = 44.0;
    let cell = vec2<i32>(floor(pixel / grid));
    var light = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let c = cell + vec2<i32>(dx, dy);
            let seed = hash(c);
            if seed > 0.55 {
                continue;
            }
            let at = (vec2<f32>(c) + vec2<f32>(hash(c + vec2<i32>(71, 3)), hash(c + vec2<i32>(5, 97)))) * grid;
            let size = 0.9 + hash(c + vec2<i32>(13, 41)) * 1.7;
            let breath = 0.45 + 0.55 * (0.5 + 0.5 * sin(t * (0.25 + seed * 0.9) + seed * 40.0));
            let d = distance(pixel, at);
            light += (smoothstep(size, 0.0, d) + exp(-d * d / (size * size * 9.0)) * 0.18) * breath;
        }
    }
    return mix(u.color_a.rgb, vec3<f32>(1.0), 0.72) * light * 0.75;
}

// Bars: soft columns standing along the bottom of the window. They sway
// gently on their own and rise with the sound, bass in the middle.
fn skyline(uv: vec2<f32>, t: f32) -> vec3<f32> {
    let columns = 28.0;
    let column = floor(uv.x * columns);
    let across = abs(fract(uv.x * columns) - 0.5);
    let position = abs((column + 0.5) / columns * 2.0 - 1.0) * 15.99;
    let energy = band(i32(position));
    let sway = 0.5 + 0.30 * sin(column * 0.55 + t * 0.35) + 0.20 * sin(column * 1.3 - t * 0.22);
    let height = 0.05 + sway * 0.12 + energy * 0.30;
    let up = 1.0 - uv.y;
    let body = smoothstep(height, height - 0.014, up) * smoothstep(0.40, 0.30, across);
    // Brightest at the top of each column, fading down into the floor.
    let shade = mix(0.30, 1.0, clamp(up / height, 0.0, 1.0));
    let tint = mix(u.color_a.rgb, u.color_b.rgb, position / 16.0);
    return tint * body * shade * (0.34 + energy * 0.40);
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

// Lays a glow over a base colour: added on dark backgrounds, tinted on light.
fn lay(base: vec3<f32>, glow: vec3<f32>) -> vec3<f32> {
    if u.extra.y > 0.5 {
        let amount = clamp(max(glow.r, max(glow.g, glow.b)), 0.0, 1.0);
        let tint = glow / max(amount, 0.0001);
        return mix(base, tint, amount * 0.85);
    }
    return base + glow;
}

// The whole-window backdrop. Every choice keeps a little of the wandering
// colour and lays its own shapes over it; nothing moves quickly.
@fragment
fn fs_backdrop(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = position.xy - u.rect.xy;
    let uv = pixel / u.rect.zw;
    let p = (uv - vec2<f32>(0.5, 0.4)) * u.rect.zw / min(u.rect.z, u.rect.w * 0.72);
    let t = u.params.x;
    let level = u.params.z;

    let mode = i32(u.params.y);
    var glow = aurora(p, t, level);
    if mode == 1 {
        glow = glow * 0.35 + ripples(p, t, level);
    } else if mode == 2 {
        glow = glow * 0.35 + skyline(uv, t);
    } else if mode == 3 {
        glow = glow * 0.40 + waves(uv, t, level);
    } else if mode == 4 {
        glow = glow * 0.45 + stars(pixel, t);
    }
    var color = lay(u.background.rgb, glow * u.background.a);

    let vignette = smoothstep(1.25, 0.25, length((uv - 0.5) * vec2<f32>(1.0, 1.15)));
    color *= mix(0.84, 1.0, vignette);

    color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
    if u.extra.x > 0.5 {
        color = to_linear(color);
    }
    return vec4<f32>(color, 1.0);
}

// The square around the clock: a soft glow behind the digits that swells a
// little with the sound, drawn over whatever is behind.
@fragment
fn fs_halo(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (position.xy - u.rect.xy) / u.rect.zw;
    let p = (uv - 0.5) * 2.0;
    var alpha = exp(-dot(p, p) * 3.0) * (0.06 + u.params.z * 0.16);
    // Fade to nothing at the edge of the square.
    alpha *= smoothstep(1.0, 0.90, length(p));
    var color = mix(u.color_a.rgb, u.color_b.rgb, 0.5);
    if u.extra.y > 0.5 {
        alpha *= 0.9;
    } else {
        alpha *= u.background.a + 0.35;
    }
    if u.extra.x > 0.5 {
        color = to_linear(color);
    }
    return vec4<f32>(color, clamp(alpha, 0.0, 1.0));
}
