use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::writes::gfx::feedback;

#[test]
fn cancelling_the_picker_does_not_start_feedback_collection() {
    let host = RecordingHost::with_script("save_feedback_zip", serde_json::Value::Null);
    let res = feedback::with_save_choice::<()>(
        &host,
        "SilverPalaceToolbox-feedback-20261226-120000.zip",
        |_| panic!("cancel must not collect status, open files, or create a ZIP"),
    )
    .unwrap();
    assert_eq!(res, None);
    let calls = host.recorded();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].op, "save_feedback_zip");
    assert_eq!(
        calls[0].args["defaultName"],
        "SilverPalaceToolbox-feedback-20261226-120000.zip"
    );
}
#[test]
fn choosing_a_destination_runs_the_writer_exactly_once_with_that_path() {
    let target = std::env::temp_dir().join("synthetic-chosen-feedback.zip");
    let host = RecordingHost::with_script("save_feedback_zip", json!(target.clone()));
    let mut calls = 0;
    let res = feedback::with_save_choice(&host, "example.zip", |p| {
        calls += 1;
        assert_eq!(p, target.as_path());
        Ok(42)
    })
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(res, Some(42));
}
#[test]
fn a_chooser_error_does_not_silently_write_to_a_default_path() {
    let host = RecordingHost::with_script("save_feedback_zip", json!({"invalid":"response"}));
    let res = feedback::with_save_choice::<()>(&host, "example.zip", |_| panic!("must not run"));
    assert_eq!(res.unwrap_err().code, "io");
}
