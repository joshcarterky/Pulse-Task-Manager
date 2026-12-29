use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=../assets/Pulse.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .expect("Install the Windows SDK")
        .flatten()
        .map(|f| f.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .expect("Missing Windows SDK rc.exe");
    let convert = PathBuf::from(env::var_os("SystemRoot").unwrap())
        .join("Microsoft.NET/Framework64/v4.0.30319/cvtres.exe");
    fs::copy("../assets/Pulse.ico", out.join("Pulse.ico")).unwrap();
    fs::write(out.join("Pulse.rc"), "101 ICON \"Pulse.ico\"\r\n").unwrap();
    assert!(
        Command::new(rc)
            .current_dir(&out)
            .args(["/nologo", "/fo", "Pulse.res", "Pulse.rc"])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(convert)
            .current_dir(&out)
            .args(["/nologo", "/machine:x64", "/out:Pulse.obj", "Pulse.res"])
            .status()
            .unwrap()
            .success()
    );
    println!(
        "cargo:rustc-link-arg-bin=pulse_native={}",
        out.join("Pulse.obj").display()
    );
}
