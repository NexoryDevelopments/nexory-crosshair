// SPDX-License-Identifier: GPL-3.0-or-later

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let defines = [
            format!("VER_MAJOR={}", env!("CARGO_PKG_VERSION_MAJOR")),
            format!("VER_MINOR={}", env!("CARGO_PKG_VERSION_MINOR")),
            format!("VER_PATCH={}", env!("CARGO_PKG_VERSION_PATCH")),
        ];
        embed_resource::compile("app.rc", &defines)
            .manifest_optional()
            .expect("embed the application icon and version metadata");
    }
}
