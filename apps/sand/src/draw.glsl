// Colours the cells of the view, draws the machines with their tiles and makes
// the hot cells glow. screen.rs puts the version and the materials' numbers above
// this.
precision highp float;
precision highp int;
precision highp usampler2D;

// One texel a cell: material (plus 128 in a lift, 64 or 192 in a hopper), shade, and temperature plus 1000 in two bytes,
// whose top bit marks what is being inspected, and the next two say what pipework the cell is in.
uniform usampler2D cells;
uniform vec3 palette[MATERIALS];
// The colours of the drills' parts, four for each mark.
uniform vec3 drills[8];
// The machines' tiles, as art.rs lays them out.
uniform sampler2D art;
uniform bool thermal;
// Whether to show the blocks that machines are built in.
uniform bool grid;
// Where the view's top left cell is within a block.
uniform ivec2 corner;
// Counts round a block, for the patterns that move.
uniform int ticks;
// The area a drag covers: left, top, right and bottom, the last two excluded.
uniform ivec4 plan;
// What the drag would build.
uniform uint planned;
// Cells drawn past each edge of the screen.
uniform int margin;
out vec4 colour;

uvec4 cell(ivec2 at) {
    return texelFetch(cells, clamp(at, ivec2(0), textureSize(cells, 0) - 1), 0);
}

float temperature(uvec4 c) {
    return float((c.b & 31u) * 256u + c.a) - 1000.0;
}

// The row of tiles in `art` for a machine, or -1.
int tile(uint material) {
    return material == WALL ? 0
        : material == LIFT ? 1
        : material == BELT_LEFT ? 2
        : material == BELT_RIGHT ? 3
        : material == HOPPER_LEFT ? 4
        : material == HOPPER_RIGHT ? 5
        : material == HEATER ? 6
        : material == COOLER ? 7
        : material == DRAIN ? 8
        : material == WATER_SPOUT ? 9
        : material == SAND_SPOUT ? 10
        : material == PIPE ? 11
        : material == INTAKE ? 12
        : material == OUTLET ? 13
        : -1;
}

// What a cell that is in a lift or a hopper is in, or none.
uint within(uint r) {
    uint bits = r >> 6u;
    return bits == 2u ? LIFT : bits == 1u ? HOPPER_LEFT : bits == 3u ? HOPPER_RIGHT : 0u;
}

// The pipe, intake or outlet that a cell is in, or none.
uint pipework(uvec4 c) {
    uint bits = (c.b >> 5u) & 3u;
    return bits == 1u ? PIPE : bits == 2u ? INTAKE : bits == 3u ? OUTLET : 0u;
}

// What machine a cell is part of, or none.
uint machine(ivec2 at) {
    uint r = cell(at).r;
    uint material = r & 63u;
    return within(r) != 0u ? within(r) : tile(material) >= 0 ? material : 0u;
}

// A machine's colour at a place in its block. `ends` is set where the cell ends a
// run of its machine, which its tile may draw differently.
vec3 tiled(uint what, ivec2 at, ivec2 in_block, out bool ends) {
    int row = tile(what) * BLOCK;
    vec4 end = vec4(0.0);
    if (in_block.x == 0 && machine(at - ivec2(1, 0)) != what) {
        end = texelFetch(art, ivec2(BLOCK * BLOCK, row + in_block.y), 0);
    } else if (in_block.x == BLOCK - 1 && machine(at + ivec2(1, 0)) != what) {
        end = texelFetch(art, ivec2(BLOCK * BLOCK + 1, row + in_block.y), 0);
    }
    ends = end.a > 0.0;
    return ends ? end.rgb : texelFetch(art, ivec2(ticks * BLOCK + in_block.x, row + in_block.y), 0).rgb;
}

// Whether what is at `at` is joined to a pipe beside it.
bool joins(ivec2 at) {
    return pipework(cell(at)) != 0u;
}

// A pipe's colour: a brass tube towards what it joins, closed where it stops,
// bevelled and lit from the top left as the drills are, with a band at each
// block of a straight run.
vec3 piped(ivec2 at, ivec2 in_block) {
    ivec2 first = at - in_block;
    bool left = joins(first + ivec2(-1, in_block.y));
    bool right = joins(first + ivec2(BLOCK, in_block.y));
    bool up = joins(first + ivec2(in_block.x, -1));
    bool down = joins(first + ivec2(in_block.x, BLOCK));
    int far = BLOCK - 1;
    bool wall = (in_block.x == 0 && !left) || (in_block.x == far && !right)
        || (in_block.y == 0 && !up) || (in_block.y == far && !down);
    // The inside of a bend, or where pipes branch.
    bool notch = (in_block.x == 0 || in_block.x == far) && (in_block.y == 0 || in_block.y == far);
    if (wall || notch) {
        return vec3(70.0, 46.0, 34.0) / 255.0;
    }
    bool across = left && right && !up && !down;
    bool along = up && down && !left && !right;
    if ((across && in_block.x == 0) || (along && in_block.y == 0)) {
        return vec3(130.0, 90.0, 54.0) / 255.0;
    }
    if ((in_block.y == 1 && !up) || (in_block.x == 1 && !left)) {
        return vec3(236.0, 200.0, 110.0) / 255.0;
    }
    if ((in_block.y == far - 1 && !down) || (in_block.x == far - 1 && !right)) {
        return vec3(146.0, 100.0, 58.0) / 255.0;
    }
    return palette[PIPE];
}

// How much of what is behind a material it hides.
float opacity(uint material) {
    return material == WATER ? 0.55
        : material == ACID ? 0.65
        : material == OIL ? 0.92
        : material == STEAM || material == SMOKE ? 0.6
        : material == FIRE ? 0.75
        : 1.0;
}

bool marked(ivec2 at) {
    return (cell(at).b & 128u) != 0u;
}

// How far in from the screen's edges a mark starts to thin out, in cells.
const float FADE = 48.0;

// Whether a mark shows at a cell: everywhere but near the screen's edges, where
// it is dithered away, never altogether, so that a thing there still shows.
bool dithered(ivec2 at) {
    ivec2 size = textureSize(cells, 0);
    ivec2 inside = min(at, size - 1 - at) - margin;
    float share = mix(0.15, 1.0, smoothstep(0.0, FADE, float(min(inside.x, inside.y))));
    // A 4 by 4 Bayer matrix, from its 2 by 2 one.
    ivec2 low = at & 1;
    ivec2 high = (at >> 1) & 1;
    int order = 4 * (2 * (low.x ^ low.y) + low.y) + 2 * (high.x ^ high.y) + high.y;
    return share > (float(order) + 0.5) / 16.0;
}

// A marked colour: a gold rim round all that is marked, and a little light on it.
vec3 pointed(ivec2 at, vec3 base) {
    if (!marked(at) || !dithered(at)) {
        return base;
    }
    bool rim = !marked(at - ivec2(1, 0)) || !marked(at + ivec2(1, 0))
        || !marked(at - ivec2(0, 1)) || !marked(at + ivec2(0, 1));
    return rim ? vec3(1.0, 0.84, 0.3) : mix(base, vec3(1.0), 0.18);
}

void main() {
    ivec2 size = textureSize(cells, 0);
    // The first row of the texture is the top of the view.
    ivec2 at = ivec2(gl_FragCoord.x, float(size.y) - gl_FragCoord.y);
    uvec4 here = cell(at);
    if ((here.r & 63u) == OVERLAY) {
        // A pipeline's own colour. Steps of the golden ratio round the wheel
        // keep each well away from the ones before.
        float hue = fract(float(here.g) * 0.618034);
        colour = vec4(clamp(abs(fract(hue + vec3(0.0, 2.0, 1.0) / 3.0) * 6.0 - 3.0) - 1.0, 0.0, 1.0) * 0.8 + 0.2, 1.0);
        return;
    }
    if (thermal) {
        float t = temperature(here);
        float hot = sqrt(max(t - 20.0, 0.0)) * 22.0;
        float cold = max(20.0 - t, 0.0) * 5.0;
        vec3 heat = vec3(20.0 + hot, hot - 235.0, 30.0 + cold + max(hot - 510.0, 0.0)) / 255.0;
        colour = vec4(pointed(at, heat), 1.0);
        return;
    }
    uint material = here.r & 63u;
    // Where in its block the cell is.
    ivec2 in_block = (at + corner) % BLOCK;
    bool edge = in_block.x == 0 || in_block.y == 0;
    vec3 base = palette[material];
    bool ends;
    if (tile(material) >= 0) {
        base = tiled(material, at, in_block, ends);
    } else if (material == DRILL || material == DRILL_MK2) {
        // The shade byte says which part. The string's thread winds down it.
        uint part = here.g;
        if (part == STRING) {
            part = (in_block.x + in_block.y + BLOCK - ticks) % BLOCK < 2 ? 2u : 0u;
        }
        base = drills[(material == DRILL ? 0 : 4) + int(part)];
    } else if (material != 0u) {
        // Ore shows in flecks of the stone it is in.
        if (material >= FIRST_DEPOSIT && material <= LAST_DEPOSIT && here.g % 5u < 2u) {
            base = palette[STONE];
        }
        base += (float(here.g % 25u) - 12.0) / 255.0;
    }
    // Pipework is behind everything: it shows where there is nothing, and
    // faintly through what can be seen through.
    uint fitted = pipework(here);
    if (fitted != 0u) {
        vec3 pipe = fitted == PIPE ? piped(at, in_block) : tiled(fitted, at, in_block, ends);
        base = material == 0u ? pipe : mix(pipe, base, opacity(material));
    }
    uint inside = within(here.r);
    if (inside != 0u) {
        // The lift shows behind whatever is in it, its rails more than the rest,
        // and all of a hopper's triangle, so that its way can be told when it is full.
        vec3 lift = tiled(inside, at, in_block, ends);
        base = material == 0u ? lift : mix(base, lift, ends || inside != LIFT ? 0.6 : 0.25);
    }
    if (grid && edge) {
        base += 0.05;
    }
    // Light from the fire and lava around, the nearer the brighter.
    float light = 0.0;
    for (int dy = -6; dy <= 6; dy += 2) {
        for (int dx = -6; dx <= 6; dx += 2) {
            uint other = cell(at + ivec2(dx, dy)).r & 63u;
            if (other == FIRE || other == LAVA) {
                light += 1.0 / (6.0 + float(dx * dx + dy * dy));
            }
        }
    }
    vec3 lit = base + vec3(1.0, 0.45, 0.1) * min(light, 0.6);
    if (all(greaterThanEqual(at, plan.xy)) && all(lessThan(at, plan.zw))) {
        // A ghost of what would be built, or the colour of taking down.
        lit = tile(planned) >= 0
            ? mix(lit, texelFetch(art, ivec2(ticks * BLOCK + in_block.x, tile(planned) * BLOCK + in_block.y), 0).rgb, 0.7) + 0.08
            : mix(lit, palette[planned], 0.6);
    }
    colour = vec4(pointed(at, lit), 1.0);
}
