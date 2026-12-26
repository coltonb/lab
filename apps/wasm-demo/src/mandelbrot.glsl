#version 300 es
// One pixel of the Mandelbrot set, by perturbation. Single precision can't tell
// neighbouring points apart this deep, but it can hold how far the orbit of this
// pixel is from the orbit of the centre, which Rust computes in double.
precision highp float;

// The orbit of the centre. Its last point repeats from there on.
uniform vec2 orbit[25];
// One pixel to the right, as a complex number: it sets the zoom and the turn.
uniform vec2 axis;
uniform float size;
uniform float shift;
out vec4 colour;

const int LIMIT = 2000;

vec2 times(vec2 a, vec2 b) {
    return vec2(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

void main() {
    // How far this pixel's c is from the centre's, and then its orbit's z.
    vec2 dc = times(gl_FragCoord.xy - size / 2.0, axis);
    vec2 dz = vec2(0.0);
    int at = 0;
    for (int step = 0; step < LIMIT; step++) {
        vec2 z = orbit[at] + dz;
        float square = dot(z, z);
        if (square > 65536.0) {
            // With a fraction, for smooth colour.
            float steps = float(step) + 1.0 - log2(log(square) / 2.0) - shift;
            colour = vec4(0.5 - 0.5 * cos(steps * 0.2 + vec3(0.0, 0.6, 1.2)), 1.0);
            return;
        }
        // Where the two orbits stop being close, measure from the start of the
        // centre's again, which is 0.
        if (square < dot(dz, dz)) {
            dz = z;
            at = 0;
        }
        dz = times(2.0 * orbit[at] + dz, dz) + dc;
        at = min(at + 1, 24);
    }
    colour = vec4(0.0, 0.0, 0.0, 1.0);
}
