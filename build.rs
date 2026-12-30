#[cfg(feature = "cpp")]
fn main() {
    // Dispatch on TARGET (not cfg!(target_os)), so cross-compilation works:
    // the cfg!s in a build script describe the host, not the target.
    let target = std::env::var("TARGET").unwrap_or_default();

    let mut build = cc::Build::new();
    build.cpp(true).file("src/esaxx.cpp").include("src");
    // Deliberately no `.static_crt(..)` call (upstream PRs #21/#19):
    // cc then follows Cargo's `crt-static` feature for the target, which
    // is dynamic (`/MD`) unless `-C target-feature=+crt-static` is set.

    if target.contains("windows-msvc") {
        // MSVC/clang-cl: `-std=c++11` is a GCC flag and only earns a
        // D9002 "ignoring unknown option" warning (upstream PR #12).
        build.flag("/EHsc");
        // Fallback for clang-cl (upstream PR #16).
        build.flag_if_supported("-fexceptions");
    } else {
        build.flag("-std=c++11");
        if target.contains("apple") {
            build.flag("-stdlib=libc++");
        }
        // Windows GNU and other targets get neither `-stdlib=libc++`
        // nor any MSVC-only flags (upstream PR #16).
    }

    build.compile("esaxx");
}

#[cfg(not(feature = "cpp"))]
fn main() {}
