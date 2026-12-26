fn main() {
    println!("cargo:rustc-check-cfg=cfg(wifi)");
    if env!("CARGO_PKG_NAME") == "env-mon-wifi" {
        println!("cargo:rustc-cfg=wifi");
    }
    println!("cargo:rustc-link-arg-bin=env-mon-pms5003=-Tlinkall.x");
}
