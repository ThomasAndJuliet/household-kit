@group(0) @binding(0) var<storage, read_write> coverage: array<u32>;
@group(0) @binding(1) var<uniform> size: u32;

struct Pose { start: f32, sweep: f32 }
@group(0) @binding(2) var<storage, read> poses: array<Pose>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= size || id.y >= size || id.z >= arrayLength(&poses)) { return; }
    let start = poses[id.z].start;
    let span = poses[id.z].sweep;
    let scale = f32(size) / 16.0;
    let p = (vec2<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5) / scale) - vec2<f32>(8.0);
    let angle = atan2(p.y, p.x) - start;
    let relative = angle - floor(angle / 6.28318530718) * 6.28318530718;
    var distance = abs(length(p) - 7.0);
    if (relative > span) {
        let a = vec2<f32>(cos(start), sin(start)) * 7.0;
        let b = vec2<f32>(cos(start + span), sin(start + span)) * 7.0;
        distance = min(length(p - a), length(p - b));
    }
    let alpha = clamp((1.0 - distance) * scale + 0.5, 0.0, 1.0);
    coverage[(id.z * size + id.y) * size + id.x] = u32(round(alpha * 255.0));
}
