use serde_json::json;
use wasm_bindgen::prelude::*;

use crate::Session;

#[wasm_bindgen(js_name = runBirdie)]
pub fn run_birdie(source: &str) -> String {
    // The playground has no terminal output or persistent bindings.
    match Session::default().run(source, &mut std::io::sink()) {
        Ok(value) => json!({ "value": value.map(|v| v.to_string()), "diagnostics": [] }),
        Err(errors) => {
            let diagnostics: Vec<_> = errors
                .into_iter()
                .map(|d| {
                    json!({
                        "code": d.code,
                        "message": d.message,
                        "startByte": d.span.start,
                        "endByte": d.span.end,
                    })
                })
                .collect();
            json!({ "value": null, "diagnostics": diagnostics })
        }
    }
    .to_string()
}
