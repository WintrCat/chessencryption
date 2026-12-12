fn main() {
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    if let Ok(result) = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
    {
        if result.status.success() {
            println!(
                "cargo:rustc-env=REV={}",
                String::from_utf8_lossy(&result.stdout).trim()
            );
            return;
        }
    }
    println!("cargo:rustc-env=REV=unknown");
}
