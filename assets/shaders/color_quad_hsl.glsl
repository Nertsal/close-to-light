varying vec2 v_vt;

#ifdef VERTEX_SHADER
uniform mat3 u_projection_matrix;
uniform mat3 u_view_matrix;
uniform mat3 u_model_matrix;

attribute vec2 a_pos;
attribute vec2 a_vt;

void main() {
    v_vt = a_vt;
    vec3 pos = u_projection_matrix * u_view_matrix * u_model_matrix * vec3(a_pos, 1.0);
    gl_Position = vec4(pos.xy, 0.0, pos.z);
}
#endif

#ifdef FRAGMENT_SHADER
uniform float u_hue;

float f(float n, float h, float l, float alpha) {
    float k0 = n + h * 12.0;
    float k = k0 - floor(k0 / 12.0) * 12.0;
    return l - alpha * max(-1.0, min(min(k - 3.0, 9.0 - k), 1.0));
}

vec4 hsl_to_rgb(vec4 hsl) {
    float h = hsl.x;
    float s = hsl.y;
    float l = hsl.z;
    float a = hsl.w;
    float alpha = s * min(l, 1.0 - l);
    return vec4(f(0.0, h, l, alpha), f(8.0, h, l, alpha), f(4.0, h, l, alpha), a);
}

void main() {
    vec4 hsl = vec4(u_hue, v_vt.x, v_vt.y, 1.0);
    vec4 color = hsl_to_rgb(hsl);
    gl_FragColor = color;
}
#endif

