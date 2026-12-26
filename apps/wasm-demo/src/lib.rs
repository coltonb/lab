//! The Mandelbrot set, computed in WebAssembly and drawn by `web/main.js`.

/// How many steps `c = x + yi` takes to escape, or `limit` if it never does.
// Exported by name. No other code in the module can claim the same name.
#[expect(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn escape_steps(x: f64, y: f64, limit: u32) -> u32 {
    let (mut re, mut im) = (0.0_f64, 0.0_f64);
    for step in 0..limit {
        if re * re + im * im > 4.0 {
            return step;
        }
        (re, im) = (re * re - im * im + x, 2.0 * re * im + y);
    }
    limit
}

#[cfg(test)]
mod tests {
    use super::escape_steps;

    #[test]
    fn points_in_the_set_never_escape() {
        assert_eq!(escape_steps(0.0, 0.0, 100), 100);
        assert_eq!(escape_steps(-1.0, 0.0, 100), 100);
    }

    #[test]
    fn points_outside_it_escape_quickly() {
        assert_eq!(escape_steps(2.0, 2.0, 100), 1);
        assert_eq!(escape_steps(1.0, 0.0, 100), 3);
    }
}
