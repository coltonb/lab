#version 300 es
// One pixel of the Mandelbrot set.
precision highp float;

uniform vec2 centre;
// One pixel to the right, as a complex number: it sets the zoom and the turn.
uniform vec2 axis;
uniform float size;
uniform float shift;
out vec4 colour;

const int LIMIT = 500;

void main() {
    vec2 offset = gl_FragCoord.xy - size / 2.0;
    vec2 c = centre + vec2(offset.x * axis.x - offset.y * axis.y,
                           offset.x * axis.y + offset.y * axis.x);
    vec2 z = vec2(0.0);
    for (int step = 0; step < LIMIT; step++) {
        float square = dot(z, z);
        if (square > 65536.0) {
            // With a fraction, for smooth colour.
            float steps = float(step) + 1.0 - log2(log(square) / 2.0) - shift;
            colour = vec4(0.5 - 0.5 * cos(steps * 0.45 + vec3(0.0, 0.6, 1.2)), 1.0);
            return;
        }
        z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
    }
    colour = vec4(0.0, 0.0, 0.0, 1.0);
}
