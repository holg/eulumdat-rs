fn main() {
    // Better panic messages in the browser console
    console_error_panic_hook::set_once();
    eulumdat_wasm::shell::mount();
}
