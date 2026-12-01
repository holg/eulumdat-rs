//! The binding generator for the Candelabra library (Swift, Kotlin):
//! `cargo run -p eulumdat-app-ffi --features bindgen --bin candelabra-bindgen -- generate --library <dylib> --language swift --out-dir <dir>`.
fn main() {
    uniffi::uniffi_bindgen_main()
}
