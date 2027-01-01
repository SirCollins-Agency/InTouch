//! Regenerate foreign-language bindings for the typed engine facade.
//!
//! Usage:
//!   cargo run -p intouch-engine --features cli --bin intouch-uniffi-bindgen -- \
//!     generate --library target/<triple>/libintouch_engine.so --language kotlin --out-dir mobile/app/src/main/java
fn main() {
    uniffi::uniffi_bindgen_main();
}
