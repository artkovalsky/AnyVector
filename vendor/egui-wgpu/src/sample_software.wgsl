fn sample_texture(in: VertexOutput) -> vec4<f32> {
    // The white texel, which everything without a texture has.
    if all(in.tex_coord == vec2<f32>(0.0)) {
        return textureLoad(r_tex_color, vec2<i32>(0, 0), 0);
    }
    let texture_size = vec2<i32>(textureDimensions(r_tex_color, 0));
    let texture_size_f = vec2<f32>(texture_size);
    if (r_tex_flags[0] & TEX_FLAG_NEAREST) != 0u {
        return textureLoad(r_tex_color, wrap_texel_coord(vec2<i32>(floor(in.tex_coord * texture_size_f)), texture_size), 0);
    }
    // (a little over, so that the center of a texel is not just below it)
    let pixel_coord = in.tex_coord * texture_size_f - 0.5 + 1.0 / 2048.0;
    let pixel_floor = vec2<i32>(floor(pixel_coord));
    let pixel_fract = fract(pixel_coord);
    let tl = textureLoad(r_tex_color, wrap_texel_coord(pixel_floor, texture_size), 0);
    // A picture in its own size: every pixel is one texel.
    if all(pixel_fract < vec2<f32>(1.0 / 1024.0)) {
        return tl;
    }
    let tr = textureLoad(r_tex_color, wrap_texel_coord(pixel_floor + vec2<i32>(1, 0), texture_size), 0);
    let bl = textureLoad(r_tex_color, wrap_texel_coord(pixel_floor + vec2<i32>(0, 1), texture_size), 0);
    let br = textureLoad(r_tex_color, wrap_texel_coord(pixel_floor + vec2<i32>(1, 1), texture_size), 0);
    return mix(mix(tl, tr, pixel_fract.x), mix(bl, br, pixel_fract.x), pixel_fract.y);
}
