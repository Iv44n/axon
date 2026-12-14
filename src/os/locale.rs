pub fn candidates() -> [Option<String>; 4] {
    let var = |k| std::env::var(k).ok();
    #[cfg(windows)]
    let system = super::windows::locale_name();
    #[cfg(not(windows))]
    let system = None;
    [var("LC_ALL"), var("LC_MESSAGES"), var("LANG"), system]
}
