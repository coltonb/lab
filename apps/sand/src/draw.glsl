// Colours the cells of the view, and makes the hot ones glow. screen.rs puts
// the version and the materials' numbers above this.
precision highp float;
precision highp int;
precision highp usampler2D;

// One texel a cell: material, shade, and temperature plus 1000 in two bytes.
uniform usampler2D cells;
uniform vec3 palette[MATERIALS];
uniform bool thermal;
uniform float scale;
out vec4 colour;

uvec4 cell(ivec2 at) {
    return texelFetch(cells, clamp(at, ivec2(0), textureSize(cells, 0) - 1), 0);
}

float temperature(uvec4 c) {
    return float(c.b * 256u + c.a) - 1000.0;
}

void main() {
    ivec2 size = textureSize(cells, 0);
    // The first row of the texture is the top of the view.
    ivec2 at = ivec2(gl_FragCoord.x / scale, float(size.y) - gl_FragCoord.y / scale);
    uvec4 here = cell(at);
    if (thermal) {
        float t = temperature(here);
        float hot = sqrt(max(t - 20.0, 0.0)) * 22.0;
        float cold = max(20.0 - t, 0.0) * 5.0;
        colour = vec4(vec3(20.0 + hot, hot - 235.0, 30.0 + cold + max(hot - 510.0, 0.0)) / 255.0, 1.0);
        return;
    }
    vec3 base = palette[here.r];
    if (here.r != 0u) {
        base += (float(here.g % 25u) - 12.0) / 255.0;
    }
    // Light from the fire and lava around, the nearer the brighter.
    float light = 0.0;
    for (int dy = -6; dy <= 6; dy += 2) {
        for (int dx = -6; dx <= 6; dx += 2) {
            uint other = cell(at + ivec2(dx, dy)).r;
            if (other == FIRE || other == LAVA) {
                light += 1.0 / (6.0 + float(dx * dx + dy * dy));
            }
        }
    }
    colour = vec4(base + vec3(1.0, 0.45, 0.1) * min(light, 0.6), 1.0);
}
