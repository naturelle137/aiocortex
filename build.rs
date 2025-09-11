use anyhow::Result;
use vergen::{BuildBuilder, CargoBuilder, Emitter};

fn main() -> Result<()> {
    // Configure vergen to capture git info when available.
    let mut emitter = Emitter::default();
    emitter.add_instructions(&BuildBuilder::all_build()?)?;
    emitter.add_instructions(&CargoBuilder::all_cargo()?)?;
    // Git information via gitcl feature removed; only build & cargo instructions emitted.
    // Manually attempt to capture a git describe string (tags preferred) and expose it
    // as VERGEN_GIT_DESCRIBE so existing runtime code can pick it up.
    if let Ok(output) = std::process::Command::new("git")
        .args(["describe", "--tags", "--always", "--dirty"])
        .output()
    {
        if output.status.success() {
            if let Ok(s) = String::from_utf8(output.stdout) {
                let desc = s.trim();
                if !desc.is_empty() {
                    println!("cargo:rustc-env=VERGEN_GIT_DESCRIBE={}", desc);
                }
            }
        }
    }
    emitter.emit()?;
    Ok(())
}
