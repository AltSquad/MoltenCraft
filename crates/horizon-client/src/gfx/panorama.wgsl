// CubeMap's position-only cube and panorama.vsh/fsh: sample its untransformed direction.
struct Projection { view_proj: mat4x4<f32> }
@group(0) @binding(0) var<uniform> projection: Projection;
@group(0) @binding(1) var panorama: texture_cube<f32>;
@group(0) @binding(2) var panorama_sampler: sampler;
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) direction: vec3<f32>,
}
// The cube's 12 triangles as corners (bit 0: x, bit 1: y, bit 2: z of CubeMap's
// 4, 7, 6, 4, 6, 5, 5, 6, 2, 5, 2, 1, 1, 2, 3, 1, 3, 0, 0, 3, 7, 0, 7, 4,
// 7, 3, 2, 7, 2, 6, 0, 4, 5, 0, 5, 1 over its corners -1,-1,-1, 1,-1,-1, 1,1,-1,
// -1,1,-1, -1,-1,1, 1,-1,1, 1,1,1, -1,1,1), packed ten 3-bit indices to a word:
// Adreno's compiler refuses a vertex position read from a constant array by
// vertex index (vkCreateGraphicsPipelines fails).
const INDICES = vec4<u32>(0x2ad6e9bcu, 0x180cb44au, 0x32e9f9c7u, 0x0000d160u);
@vertex fn vs_panorama(@builtin(vertex_index) index: u32) -> Out {
    let c = (INDICES[index / 10u] >> ((index % 10u) * 3u)) & 7u;
    let position = vec3(
        f32((c ^ (c >> 1u)) & 1u),
        f32((c >> 1u) & 1u),
        f32((c >> 2u) & 1u),
    ) * 2.0 - 1.0;
    var out: Out;
    out.clip = projection.view_proj * vec4(position, 1.0);
    out.direction = position;
    return out;
}
@fragment fn fs_panorama(in: Out) -> @location(0) vec4<f32> {
    return textureSample(panorama, panorama_sampler, in.direction);
}
