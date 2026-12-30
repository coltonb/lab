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
// The cell of the world at the view's top left.
uniform ivec2 corner;
// Whether there is a sky behind the world, which the icons have none of.
uniform bool sky;
// How many ticks the world has run, for the clouds to drift by.
uniform int clock;
// Counts round a block, for the patterns that move.
uniform int ticks;
// The area a drag covers: left, top, right and bottom, the last two excluded.
uniform ivec4 plan;
// What the drag would build.
uniform uint planned;
// Cells drawn past each edge of the screen.
uniform int margin;
// How far in from the screen's edges a mark starts to thin out, in cells.
uniform float fade;
out vec4 colour;

uvec4 cell(ivec2 at) {
    return texelFetch(cells, clamp(at, ivec2(0), textureSize(cells, 0) - 1), 0);
}

float temperature(uvec4 c) {
    return float((c.b & 31u) * 256u + c.a) - 1000.0;
}

// `tile(material)` is the row of tiles in `art` for a machine, or -1. screen.rs
// writes it here, from `art::MACHINES`.
//TILE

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

// A machine's colour at a place in its block, with its alpha, which is 0 where the
// tile leaves what is there. `ends` is set where the cell ends a run of its
// machine, which its tile may draw differently.
vec4 tiled(uint what, ivec2 at, ivec2 in_block, out bool ends) {
    int row = tile(what) * BLOCK;
    vec4 end = vec4(0.0);
    if (in_block.x == 0 && machine(at - ivec2(1, 0)) != what) {
        end = texelFetch(art, ivec2(BLOCK * BLOCK, row + in_block.y), 0);
    } else if (in_block.x == BLOCK - 1 && machine(at + ivec2(1, 0)) != what) {
        end = texelFetch(art, ivec2(BLOCK * BLOCK + 1, row + in_block.y), 0);
    }
    ends = end.a > 0.0;
    return ends ? vec4(end.rgb, 1.0) : texelFetch(art, ivec2(ticks * BLOCK + in_block.x, row + in_block.y), 0);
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

// Whether a mark shows at a cell: everywhere but near the screen's edges, where
// it is dithered away, never altogether, so that a thing there still shows.
bool dithered(ivec2 at) {
    ivec2 size = textureSize(cells, 0);
    ivec2 inside = min(at, size - 1 - at) - margin;
    float share = mix(0.15, 1.0, smoothstep(0.0, fade, float(min(inside.x, inside.y))));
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

// Whether a material gives off light.
bool glows(uint material) {
    return material == FIRE || material == LAVA || (material >= FIRST_GLOWING && material <= LAST_GLOWING);
}

// The rows of the world between which the open air turns into the dark of
// underground: about as low as the surface gets, and somewhat below.
const float DUSK = 580.0;
const float NIGHT = 660.0;

// How much daylight reaches a row of the world.
float day(float row) {
    return 1.0 - smoothstep(DUSK, NIGHT, row);
}

float random(ivec2 at) {
    uint h = uint(at.x) * 0x8da6b343u ^ uint(at.y) * 0xd8163841u;
    h ^= h >> 13;
    h *= 0x5bd1e995u;
    return float((h ^ (h >> 15)) & 255u) / 255.0;
}

// Smooth noise from 0 to 1.
float noise(vec2 p) {
    ivec2 i = ivec2(floor(p));
    vec2 f = smoothstep(0.0, 1.0, fract(p));
    return mix(
        mix(random(i), random(i + ivec2(1, 0)), f.x),
        mix(random(i + ivec2(0, 1)), random(i + ivec2(1, 1)), f.x),
        f.y);
}

// How thick the cloud is at a place among the clouds: wider than it is tall, and
// ragged at the edges.
float cloud(vec2 p) {
    p /= vec2(90.0, 45.0);
    return noise(p) * 0.6 + noise(p * 2.7) * 0.28 + noise(p * 7.0) * 0.12;
}

// The sky at a cell of the view. The clouds move half as far as the world does,
// so that they seem far behind it.
vec3 skied(ivec2 at) {
    float row = float(at.y + corner.y);
    vec3 air = mix(vec3(70.0, 132.0, 214.0), vec3(176.0, 218.0, 244.0), smoothstep(200.0, 580.0, row)) / 255.0;
    vec2 far = vec2(at) + vec2(corner) * 0.5 + vec2(float(clock) / 20.0, 0.0);
    float thick = cloud(far);
    // In three flat shades, lit from above, as befits cells.
    float there = step(0.62, thick) * (1.0 - smoothstep(470.0, 540.0, row));
    vec3 white = cloud(far - vec2(0.0, 6.0)) < 0.62 ? vec3(1.0)
        : thick > 0.72 ? vec3(0.93, 0.96, 0.99) : vec3(0.85, 0.91, 0.98);
    air = mix(air, white, there);
    return mix(palette[0], air, day(row));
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
    vec3 base = material == 0u && sky ? skied(at) : palette[material];
    bool ends;
    if (tile(material) >= 0) {
        vec4 drawn = tiled(material, at, in_block, ends);
        if (drawn.a > 0.0) {
            base = drawn.rgb;
        }
    } else if (material == DRILL || material == DRILL_MK2) {
        // The shade byte says which part. The string's thread winds down it.
        uint part = here.g;
        if (part == STRING) {
            part = (in_block.x + in_block.y + BLOCK - ticks) % BLOCK < 2 ? 2u : 0u;
        }
        base = drills[(material == DRILL ? 0 : 4) + int(part)];
    } else if (material != 0u) {
        // Ore shows in flecks of the stone it is in.
        bool deposit = (material >= FIRST_DEPOSIT && material <= LAST_DEPOSIT) || material == LAST_GLOWING;
        if (deposit && here.g % 5u < 2u) {
            base = palette[STONE];
        }
        base += (float(here.g % 25u) - 12.0) / 255.0;
    }
    // Pipework is behind everything: it shows where there is nothing, and
    // faintly through what can be seen through.
    uint fitted = pipework(here);
    if (fitted != 0u) {
        vec3 pipe = fitted == PIPE ? piped(at, in_block) : tiled(fitted, at, in_block, ends).rgb;
        base = material == 0u ? pipe : mix(pipe, base, opacity(material));
    }
    uint inside = within(here.r);
    if (inside != 0u) {
        // The lift shows behind whatever is in it, its rails more than the rest,
        // and all of a hopper's triangle, so that its way can be told when it is full.
        // Past the triangle a hopper's tile is clear, and what is behind shows.
        vec4 lift = tiled(inside, at, in_block, ends);
        if (lift.a > 0.0) {
            base = material == 0u ? lift.rgb : mix(base, lift.rgb, ends || inside != LIFT ? 0.6 : 0.25);
        }
    }
    // Light from the fire, lava, melts and burning coal around, and from the
    // open sky, the nearer the brighter.
    float light = 0.0;
    float sun = 0.0;
    for (int dy = -6; dy <= 6; dy += 2) {
        for (int dx = -6; dx <= 6; dx += 2) {
            uint other = cell(at + ivec2(dx, dy)).r & 63u;
            float near = 1.0 / (6.0 + float(dx * dx + dy * dy));
            if (glows(other)) {
                light += near;
            } else if (other == 0u || other == STEAM || other == SMOKE) {
                sun += near * day(float(at.y + dy + corner.y));
            }
        }
    }
    // The sun warms what is open to it, and what is deep is dimmer. What glows
    // makes its own light, and machines stay easy to tell apart.
    if (sky && material != 0u && !glows(material) && tile(material) < 0) {
        base *= mix(1.0, 0.75, smoothstep(DUSK, 800.0, float(at.y + corner.y)));
        base += vec3(0.2, 0.16, 0.08) * min(sun * 0.6, 1.0);
    }
    // Less on a melt, or they would all look like lava.
    float share = material >= FIRST_GLOWING && material < FIRST_GLOWING + 4u ? 0.2 : 1.0;
    vec3 lit = base + vec3(1.0, 0.45, 0.1) * min(light, 0.6) * share;
    if (grid && edge) {
        lit += 0.05;
    }
    if (all(greaterThanEqual(at, plan.xy)) && all(lessThan(at, plan.zw))) {
        // A ghost of what would be built, or the colour of taking down.
        if (tile(planned) < 0) {
            lit = mix(lit, palette[planned], 0.6);
        } else {
            vec4 ghost = texelFetch(art, ivec2(ticks * BLOCK + in_block.x, tile(planned) * BLOCK + in_block.y), 0);
            if (ghost.a > 0.0) {
                lit = mix(lit, ghost.rgb, 0.7) + 0.08;
            }
        }
    }
    colour = vec4(pointed(at, lit), 1.0);
}
