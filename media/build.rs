fn main() {
    println!("cargo:rerun-if-changed=login.rc");
    let res = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("login.res");
    assert!(std::process::Command::new("rc.exe").args(["/nologo","/fo"]).arg(&res).arg("login.rc").status().unwrap().success());
    println!("cargo:rustc-link-arg-cdylib={}",res.display());
}
