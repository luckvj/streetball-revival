// The players' second pass (`Texture_ToonShade_Skin`/`Texture_ToonShade2_Skin`
// on VU1, see crate::gloss) and the ball's (`Texture_ToonShade3`): the court's
// specular map at a sphere-map coordinate computed per vertex from the
// view-space normal and interpolated across each triangle, blended over the
// unlit first pass by the GS on the frame's 8-bit values (the players draw for
// a DisplaySpace camera, so the colours here are those values already).

import bevy_pbr::render::{
    forward_io::{Vertex, UncompressedVertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

@if(SKINNED)
import bevy_pbr::render::skinning;

@if(MORPH_TARGETS)
import bevy_pbr::render::{
    mesh_bindings::mesh,
    morph::{morph_position, morph_normal, morph_tangent, layer_count, weight_at},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var gloss_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var gloss_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> rigid: vec4<f32>;

struct GlossVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @if(VERTEX_UVS_A)
    @location(2) uv: vec2<f32>,
    @if(VERTEX_UVS_B)
    @location(3) uv_b: vec2<f32>,
    @if(VERTEX_TANGENTS)
    @location(4) world_tangent: vec4<f32>,
    @if(VERTEX_COLORS)
    @location(5) color: vec4<f32>,
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    @location(6) @interpolate(flat) instance_index: u32,
    @if(VISIBILITY_RANGE_DITHER)
    @location(7) @interpolate(flat) visibility_range_dither: i32,
    @location(8) gloss_st: vec2<f32>,
}

@if(MORPH_TARGETS)
fn morph_vertex(vertex_in: UncompressedVertex, instance_index: u32) -> UncompressedVertex {
    var vertex = vertex_in;
    let first_vertex = mesh[instance_index].first_vertex_index;
    let vertex_index = vertex.index - first_vertex;
    let morph_descriptor_index = mesh[instance_index].morph_descriptor_index;

    let weight_count = layer_count(morph_descriptor_index);
    for (var i: u32 = 0u; i < weight_count; i++) {
        let weight = weight_at(i, morph_descriptor_index);
        if weight == 0.0 {
            continue;
        }
        vertex.position += weight * morph_position(vertex_index, i, morph_descriptor_index);
        @if(VERTEX_NORMALS)
        vertex.normal += weight * morph_normal(vertex_index, i, morph_descriptor_index);
        @if(VERTEX_TANGENTS)
        vertex.tangent += vec4(weight * morph_tangent(vertex_index, i, morph_descriptor_index), 0.0);
    }
    return vertex;
}

@vertex
fn vertex(vertex_no_morph: Vertex) -> GlossVertexOutput {
    var out: GlossVertexOutput;
    let uncompressed_vertex_no_morph = decompress_vertex(vertex_no_morph, vertex_no_morph.instance_index);
@if(MORPH_TARGETS)
    var vertex = morph_vertex(uncompressed_vertex_no_morph, vertex_no_morph.instance_index);
@else
    var vertex = uncompressed_vertex_no_morph;

    let mesh_world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);

@if(SKINNED)
    var world_from_local = skinning::skin_model(
        vertex.joint_indices,
        vertex.joint_weights,
        vertex_no_morph.instance_index
    );
@else
    var world_from_local = mesh_world_from_local;

@if(VERTEX_NORMALS && SKINNED)
    out.world_normal = skinning::skin_normals(world_from_local, vertex.normal);
@if(VERTEX_NORMALS && !SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_no_morph.instance_index
    );

@if(VERTEX_POSITIONS)
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
@if(VERTEX_POSITIONS)
    out.position = position_world_to_clip(out.world_position.xyz);

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_no_morph.instance_index
    );

@if(VERTEX_COLORS)
    out.color = vertex.color;

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_no_morph.instance_index;

@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_no_morph.instance_index, mesh_world_from_local[3]);

    // The program turns the normal by the model-view-projection rows and
    // divides each axis by the projection's diagonal (VU 263..265), which
    // leaves the view-space normal; x and y are then scaled by 0.49 (y
    // negated, the texture's rows run down) before the length is taken.
    let n = (view.view_from_world * vec4(out.world_normal, 0.0)).xyz;
    let v = vec3(0.49 * n.x, -0.49 * n.y, n.z);
    var st = vec2(0.49) + 0.49 * v.xy * inverseSqrt(max(dot(v, v), 1e-12));
    // The ball's program (Texture_ToonShade3) takes no length: its normal,
    // scaled by the model's constant (VU 57), comes out of unit length.
    if rigid.x > 0.5 {
        st = vec2(0.49) + v.xy;
    }
    out.gloss_st = st;

    return out;
}

@fragment
fn fragment(in: GlossVertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var vertex_out: VertexOutput;
    vertex_out.position = in.position;
    vertex_out.world_position = in.world_position;
    vertex_out.world_normal = in.world_normal;
@if(VERTEX_UVS_A)
    vertex_out.uv = in.uv;
@if(VERTEX_UVS_B)
    vertex_out.uv_b = in.uv_b;
@if(VERTEX_TANGENTS)
    vertex_out.world_tangent = in.world_tangent;
@if(VERTEX_COLORS)
    vertex_out.color = in.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    vertex_out.instance_index = in.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    vertex_out.visibility_range_dither = in.visibility_range_dither;

    var pbr_input = pbr_input_from_standard_material(vertex_out, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    let base = pbr_input.material.base_color;

    let t = textureSample(gloss_texture, gloss_sampler, in.gloss_st) * 255.0;

    // Vertex colour 0x7f, TFX modulate, TCC on: (texel * 0x7f) >> 7. ALPHA_1
    // (A Cd, B 0, C As, D Cs): Cd * As >> 7, plus Cs, clamped (COLCLAMP).
    let a_s = floor(t.a * 127.0 / 128.0);
    let c_s = floor(t.rgb * 127.0 / 128.0);
    let c_d = round(clamp(base.rgb, vec3(0.0), vec3(1.0)) * 255.0);
    let c = min(floor(c_d * a_s / 128.0) + c_s, vec3(255.0));

    var out: FragmentOutput;
    out.color = vec4(c / 255.0, base.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
