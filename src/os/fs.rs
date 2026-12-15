use std::{fs::DirBuilder, io, path::Path};

pub const EDITOR: Option<&str> = if cfg!(windows) { Some("notepad") } else { None };

pub fn private(path: &Path, dir: bool) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(if dir { 0o700 } else { 0o600 }))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, dir);
        Ok(())
    }
}

pub fn private_dirs() -> DirBuilder {
    let mut b = DirBuilder::new();
    owner_only(&mut b);
    b
}

#[cfg(unix)]
fn owner_only(b: &mut DirBuilder) {
    std::os::unix::fs::DirBuilderExt::mode(b, 0o700);
}

#[cfg(not(unix))]
fn owner_only(_: &mut DirBuilder) {}
