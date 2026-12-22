// Mesh shader: draws a textured mesh, tinted by a color per vertex.

// Data shared by every vertex in a draw call, sent from Rust.
struct CameraUniform {
    // Turns world positions into clip space positions.
    view_proj: mat4x4<f32>,
};

// `@group(0) @binding(0)` must match the bind group layout in Rust.
@group(0) @binding(0)
var<uniform> camera: CameraUniform;

// Data for one object: where it is and how it is turned.
struct ModelUniform {
    // Turns the object's own (local) positions into world positions.
    matrix: mat4x4<f32>,
};

// Group 1 changes for every object; group 0 stays the same for the frame.
@group(1) @binding(0)
var<uniform> model: ModelUniform;

// The image and the rules for reading it (the sampler). Group 2 holds the
// material: everything about how a surface looks.
@group(2) @binding(0)
var color_texture: texture_2d<f32>;
@group(2) @binding(1)
var color_sampler: sampler;

// Data for one vertex, read from the vertex buffer.
// `@location(n)` must match `shader_location` in the Rust vertex layout.
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

// Data passed from the vertex shader to the fragment shader.
struct VertexOutput {
    // Final position on screen, in clip space (-1..1 on X and Y).
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

// Runs once per vertex.
@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    // Local -> world (model), then world -> clip space (view_proj).
    // Read right to left: the model matrix runs first.
    let world_position = model.matrix * vec4<f32>(in.position, 1.0);
    out.clip_position = camera.view_proj * world_position;
    out.color = in.color;
    out.uv = in.uv;
    return out;
}

// Runs once per pixel covered by the triangle.
// `in.color` and `in.uv` are already blended between the 3 vertices, so each
// pixel gets its own spot in the image.
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(color_texture, color_sampler, in.uv);
    // Multiplying tints the texture: white keeps it, red keeps only its red.
    return vec4<f32>(texel.rgb * in.color, texel.a);
}
