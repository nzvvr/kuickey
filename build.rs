fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/shortcnt.rc");
        println!("cargo:rerun-if-changed=assets/shortcnt.ico");
        println!("cargo:rerun-if-changed=assets/shortcnt-light.ico");
        // Windows uses four numeric components. The installer reads these from the EXE.
        let revision = match env!("CARGO_PKG_VERSION_PRE").split_once('.') {
            Some((stage, n)) => {
                let n: u32 = n.parse().expect("expected a numeric prerelease");
                assert!(n <= 9999);
                match stage {
                    "alpha" => n,
                    "beta" => 10000 + n,
                    "rc" => 20000 + n,
                    _ => panic!("unknown prerelease stage"),
                }
            }
            None => 65535,
        };
        let version = env!("CARGO_PKG_VERSION");
        let numbers = version.split(['-', '+']).next().unwrap().replace('.', ",");
        embed_resource::compile_for(
            "assets/shortcnt.rc",
            [env!("CARGO_PKG_NAME")],
            embed_resource::ParamsMacrosAndIncludeDirs(
                [
                    format!("APP_VERSION=\"{version}\""),
                    format!("FILE_VERSION={numbers},{revision}"),
                ],
                ["assets"],
            ),
        )
        .manifest_required()
        .expect("could not embed Shortcnt resources");
    }
}
