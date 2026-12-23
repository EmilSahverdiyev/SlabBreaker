fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rustc-link-arg-bin=slab-game=/EXPORT:NvOptimusEnablement");
        println!("cargo:rustc-link-arg-bin=slab-game=/EXPORT:AmdPowerXpressRequestHighPerformance");
    }
}
