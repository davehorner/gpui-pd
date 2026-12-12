use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=vendor/pure-data");
    if env::var_os("CARGO_FEATURE_NATIVE").is_none() || env::var("CARGO_CFG_TARGET_FAMILY").as_deref() == Ok("wasm") { return; }
    let source = PathBuf::from("vendor/pure-data");
    let makefile = fs::read_to_string(source.join("libpd/Makefile")).unwrap().replace("\\\n", " ");
    let mut build = cc::Build::new();
    println!("cargo:rerun-if-changed=src/pd_editor.c");
    println!("cargo:rerun-if-changed=src/pd_native_helpers.c");
    build.file("src/pd_native_helpers.c");
    build.file(source.join("extra/bob~/bob~.c"));
    build.file(source.join("extra/lrshift~/lrshift~.c"));
    build.file("src/pd_editor.c").define("GPUI_PD_NATIVE",None);
    build.include(source.join("src")).define("PD", None).define("PD_INTERNAL", None)
        .define("PDINSTANCE", None).define("PDTHREADS", Some(if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){"0"}else{"1"})).define("USEAPI_DUMMY", None).define("LIBPD_NO_NUMERIC", None)
        .define("EXTERN", Some("extern")).warnings(false).opt_level(2);
    for variable in ["PDSRC", "LIBPDSRC"] {
        let prefix = format!("{variable} = ");
        let line = makefile.lines().find_map(|line| line.strip_prefix(&prefix)).unwrap();
        for file in line.split_whitespace() { build.file(source.join("src").join(file)); }
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        build.include("compat");
        build.define("WIN32", None).define("_WIN32", None).define("_CRT_SECURE_NO_WARNINGS", None)
            .flag_if_supported("/std:c11").flag_if_supported("/experimental:c11atomics");
        println!("cargo:rustc-link-lib=ws2_32");
        println!("cargo:rustc-link-lib=winmm");
    } else {
        build.define("HAVE_UNISTD_H", None).define("HAVE_ALLOCA_H", None);
        let target_os=env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
        if matches!(target_os.as_str(),"macos"|"ios") {
            build.define("HAVE_MACHINE_ENDIAN_H",None);
        }
        if matches!(target_os.as_str(),"linux"|"android") {
            build.define("HAVE_ENDIAN_H", None);
            println!("cargo:rustc-link-lib=m");
            println!("cargo:rustc-link-lib=dl");
            if target_os=="linux" {println!("cargo:rustc-link-lib=pthread");}
        }
        if target_os=="android" {
            // glob entered Bionic in API 28. Resolve it at runtime so the host
            // can retain API 26 support; older devices report a file-glob error.
            build.include("compat/android").file("compat/android/glob.c");
        }
    }
    build.compile("pd_engine");
}
