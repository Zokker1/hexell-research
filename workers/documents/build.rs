fn main() {
    cc::Build::new()
        .cpp(true)
        .flag("/std:c++17")
        .file("sandbox.cpp")
        .compile("hexel_guard");
    println!("cargo:rustc-link-lib=userenv");
    println!("cargo:rustc-link-lib=comdlg32");
    println!("cargo:rustc-link-lib=advapi32");
    println!("cargo:rustc-link-lib=ole32");
    println!("cargo:rerun-if-changed=sandbox.cpp");
}
