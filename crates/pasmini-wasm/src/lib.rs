use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn language_info() -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&pasmini::language_info())
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
pub fn lint(source: &str) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&pasmini::lint(source))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen(js_name = formatSource)]
pub fn format_source(source: &str) -> String {
    pasmini::format(source)
}

#[wasm_bindgen]
pub fn compile(source: &str) -> Result<JsValue, JsValue> {
    let result = match pasmini::compile(source) {
        Ok(output) => CompileResult {
            ok: true,
            wasm: output.wasm,
            diagnostics: output.diagnostics,
            metadata: Some(output.metadata),
        },
        Err(diagnostics) => CompileResult {
            ok: false,
            wasm: Vec::new(),
            diagnostics,
            metadata: None,
        },
    };

    serde_wasm_bindgen::to_value(&result).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
pub fn adapter(wasm_file_name: &str) -> Result<String, JsValue> {
    adapter_core::adapter_for_language(&pasmini::language_info(), wasm_file_name)
        .ok_or_else(|| JsValue::from_str("no adapter generator for Delphi/Object Pascal"))
}

#[wasm_bindgen(js_name = adapterTest)]
pub fn adapter_test(
    adapter_file_name: &str,
    example_id: Option<String>,
) -> Result<String, JsValue> {
    adapter_core::adapter_test_for_language(
        &pasmini::language_info(),
        adapter_file_name,
        example_id.as_deref(),
    )
    .ok_or_else(|| JsValue::from_str("no adapter test generator for Delphi/Object Pascal"))
}

#[derive(serde::Serialize)]
struct CompileResult {
    ok: bool,
    wasm: Vec<u8>,
    diagnostics: Vec<language_core::Diagnostic>,
    metadata: Option<language_core::CompileMetadata>,
}
