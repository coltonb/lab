// Colours the cells of the view, and makes the hot ones glow. screen.rs puts
// the version and the materials' numbers above this.
precision highp float;
precision highp int;
precision highp usampler2D;

// One texel a cell: material (plus 128 in a lift), shade, and temperature plus 1000 in two bytes.
uniform usampler2D cells;
uniform vec3 palette[MATERIALS];
uniform bool thermal;
// Whether to show the blocks that machines are built in.
uniform bool grid;
// Where the view's top left cell is within a block.
uniform ivec2 corner;
// Counts round a block, for the patterns that move.
uniform int ticks;
// The area a drag covers: left, top, right and bottom, the last two excluded.
uniform ivec4 plan;
uniform vec3 plan_colour;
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
    ivec2 at = ivec2(gl_FragCoord.x, float(size.y) - gl_FragCoord.y);
    uvec4 here = cell(at);
    if (thermal) {
        float t = temperature(here);
        float hot = sqrt(max(t - 20.0, 0.0)) * 22.0;
        float cold = max(20.0 - t, 0.0) * 5.0;
        colour = vec4(vec3(20.0 + hot, hot - 235.0, 30.0 + cold + max(hot - 510.0, 0.0)) / 255.0, 1.0);
        return;
    }
    uint material = here.r & 127u;
    // Where in its block the cell is.
    ivec2 in_block = (at + corner) % BLOCK;
    bool edge = in_block.x == 0 || in_block.y == 0;
    vec3 base = palette[material];
    if (material == WALL) {
        base *= edge ? 0.7 : 1.0;
    } else if (material == BELT_LEFT || material == BELT_RIGHT) {
        // An arrow head that travels the belt's way.
        int way = material == BELT_LEFT ? -1 : 1;
        int along = (way * in_block.x - ticks + abs(in_block.y - 2) + 2 * BLOCK) % BLOCK;
        base *= along == 0 ? 1.6 : 0.65;
    } else if (material != 0u) {
        base += (float(here.g % 25u) - 12.0) / 255.0;
    }
    if (here.r >= 128u) {
        // An arrow head that rises, behind whatever is in the lift.
        bool arrow = (in_block.y + ticks - abs(in_block.x - 2) + BLOCK) % BLOCK == 0;
        if (material == 0u) {
            base = palette[LIFT] * (arrow ? 1.8 : 0.7);
        } else {
            base = mix(base, palette[LIFT], 0.2);
        }
    }
    if (grid && edge) {
        base += 0.05;
    }
    // Light from the fire and lava around, the nearer the brighter.
    float light = 0.0;
    for (int dy = -6; dy <= 6; dy += 2) {
        for (int dx = -6; dx <= 6; dx += 2) {
            uint other = cell(at + ivec2(dx, dy)).r & 127u;
            if (other == FIRE || other == LAVA) {
                light += 1.0 / (6.0 + float(dx * dx + dy * dy));
            }
        }
    }
    vec3 lit = base + vec3(1.0, 0.45, 0.1) * min(light, 0.6);
    if (all(greaterThanEqual(at, plan.xy)) && all(lessThan(at, plan.zw))) {
        lit = mix(lit, plan_colour, 0.6);
    }
    colour = vec4(lit, 1.0);
}
