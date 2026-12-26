//! Writes the JavaScript that loads a `wasm-bindgen` module, as the
//! `wasm-bindgen` CLI would with `--target web --no-typescript`. Built from the
//! workspace, so that `Cargo.lock` pins it.

use wasm_bindgen_cli_support::Bindgen;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, out_dir, out_name] = args.as_slice() else {
        return Err("usage: wasm-bindgen-tool <input.wasm> <out-dir> <out-name>".into());
    };
    Bindgen::new()
        .input_path(input)
        .out_name(out_name)
        .typescript(false)
        // So that `init()` finds the `.wasm` beside the script, as with the CLI.
        .omit_default_module_path(false)
        .web(true)?
        .generate(out_dir)?;
    Ok(())
}
