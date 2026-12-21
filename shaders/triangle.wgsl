// First shader: draws vertices with a color per vertex.
// The GPU blends the colors smoothly across the triangle.

// Data for one vertex, read from the vertex buffer.
// `@location(n)` must match `shader_location` in the Rust vertex layout.
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
};

// Data passed from the vertex shader to the fragment shader.
struct VertexOutput {
    // Final position on screen, in clip space (-1..1 on X and Y).
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec3<f32>,
};

// Runs once per vertex (3 times for one triangle).
@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(in.position, 1.0);
    out.color = in.color;
    return out;
}

// Runs once per pixel covered by the triangle.
// `in.color` is already blended between the 3 vertex colors.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color, 1.0);
}
