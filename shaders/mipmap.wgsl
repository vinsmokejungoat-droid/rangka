// Mipmap shader: draws an image at half its size.

@group(0) @binding(0)
var source: texture_2d<f32>;
@group(0) @binding(1)
var source_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One big triangle that covers the whole target, made without any vertex
// buffer. Corners 0, 1, 2 get the UVs (0, 0), (2, 0) and (0, 2); the parts
// outside 0..1 fall off the target.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    var out: VertexOutput;
    out.uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    // UV (0, 0) is the top-left, but clip space has Y pointing up.
    out.clip_position = vec4<f32>(out.uv.x * 2.0 - 1.0, 1.0 - out.uv.y * 2.0, 0.0, 1.0);
    return out;
}

// Each new pixel sits exactly between 4 old ones, so the linear sampler
// returns their average.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, in.uv);
}
