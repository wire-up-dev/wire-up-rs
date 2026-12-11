use app::services::error_reports;

#[laravel::test]
async fn a_captured_backtrace_lists_the_application_frames() {
    unsafe { std::env::set_var("RUST_LIB_BACKTRACE", "1") };
    let app = app::testing::create();

    let report = app
        .scope(async || error_reports::capture(&laravel::Error::from(std::io::Error::other("disk full"))))
        .await;

    assert!(
        report
            .trace
            .iter()
            .any(|frame| frame.starts_with("tests/error_backtraces.rs:")
                && frame.ends_with(" a_captured_backtrace_lists_the_application_frames()")),
        "{:?}",
        report.trace
    );
    assert!(report.trace.iter().all(|frame| !frame.contains("/rustc/")));
}
