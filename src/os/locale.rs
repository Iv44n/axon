pub fn candidates() -> [Option<String>; 4] {
    let var = |k| std::env::var(k).ok();
    // Windows has no locale variables: the user's own setting (`es-ES`).
    #[cfg(windows)]
    let system = super::windows::locale_name();
    #[cfg(not(windows))]
    let system = None;
    [var("LC_ALL"), var("LC_MESSAGES"), var("LANG"), system]
}
