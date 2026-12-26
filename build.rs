fn main() {
    println!("cargo:rerun-if-env-changed=MONITOR_NAME");
    if let Some(name) = std::env::var_os("MONITOR_NAME") {
        let name = name.to_str().expect("MONITOR_NAME must be UTF-8");
        assert!(
            !name.trim().is_empty()
                && name.len() <= 64
                && !name
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '"' | '\\')),
            "MONITOR_NAME must be 1–64 bytes without quotes, backslashes or control characters"
        );
    }
    println!("cargo:rustc-check-cfg=cfg(wifi)");
    if env!("CARGO_PKG_NAME") == "env-mon-wifi" {
        println!("cargo:rustc-cfg=wifi");
    }
    println!("cargo:rustc-link-arg-bin=env-mon-pms5003=-Tlinkall.x");
}
