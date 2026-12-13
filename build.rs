fn main() {
    if std::env::var("TARGET").is_ok_and(|target| target.ends_with("windows-msvc")) {
        // GPUI + the scripting runtime need more than the MSVC default stack.
        println!("cargo:rustc-link-arg-bin=gpui-pd=/STACK:16777216");
        println!("cargo:rustc-link-arg-bin=gpui-pd-shell=/STACK:16777216");
    }
}
