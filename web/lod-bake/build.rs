fn main() {
    println!("cargo:rerun-if-changed=../vendor/meshoptimizer");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .file("../vendor/meshoptimizer/simplifier.cpp")
        .file("../vendor/meshoptimizer/vcacheoptimizer.cpp")
        .compile("meshoptimizer");
}
