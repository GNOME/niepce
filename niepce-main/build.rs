fn main() {
    if let Ok(asan) = std::env::var("ASAN_LIBS") {
        println!("cargo:rustc-link-lib={asan}");
    }
    if let Ok(rpath) = std::env::var("RPATH") {
        println!("cargo:rustc-link-arg=-Wl,-rpath={rpath}");
    }
}
