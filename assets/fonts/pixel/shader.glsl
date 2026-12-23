varying vec2 v_uv;
varying vec4 v_color;

#ifdef VERTEX_SHADER
attribute vec2 a_pos;
attribute vec2 i_pos;
attribute vec2 i_size;
attribute vec2 i_uv_pos;
attribute vec2 i_uv_size;
attribute float i_z;
attribute vec4 i_color;

uniform mat3 u_projection_matrix;
uniform mat3 u_view_matrix;
attribute mat3 i_model_matrix;
uniform ivec2 u_framebuffer_size;

void main() {
    v_color = i_color;
    v_uv = i_uv_pos + a_pos * i_uv_size;
    vec3 pos = u_projection_matrix * u_view_matrix * i_model_matrix * vec3(i_pos + a_pos * i_size, 1.0);
    gl_Position = vec4(pos.xy, i_z, pos.z);
}
#endif

#ifdef FRAGMENT_SHADER
uniform sampler2D u_texture;
uniform ivec2 u_texture_size;

void main() {
    float value = smoothTexture2D(v_uv, u_texture, u_texture_size).a;
    if (value < 0.1) {
        discard;
    }
    gl_FragColor = v_color * value;
}
#endif
