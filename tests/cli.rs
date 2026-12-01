use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const SAMPLE: &str = "1\n00:00:01,000 --> 00:00:02,000\nHello\n";

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mp3totext-subtitles"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn converts_utf8_bom_crlf_and_multiline_text_with_extended_hours() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("in.srt"),
        "\u{feff}1\r\n100:00:00,010 --> 100:00:02,000\r\n中文 & <caption>\r\nA --> B\r\n",
    )
    .unwrap();
    let result = run(
        dir.path(),
        &["convert", "in.srt", "--to", "vtt", "-o", "out.vtt"],
    );
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        fs::read_to_string(dir.path().join("out.vtt")).unwrap(),
        "WEBVTT\n\n100:00:00.010 --> 100:00:02.000\n中文 &amp; &lt;caption&gt;\nA --&gt; B\n\n",
    );
}

#[test]
fn checks_all_files_and_reports_bad_timestamps() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("good.SRT"), SAMPLE).unwrap();
    fs::write(
        dir.path().join("bad.srt"),
        SAMPLE.replace("00:00:02", "00:60:02"),
    )
    .unwrap();
    fs::write(dir.path().join("ignore.txt"), "irrelevant").unwrap();
    let result = run(dir.path(), &["check", "."]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains("good.SRT: OK"));
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("bad.srt") && stderr.contains("cue 1: invalid end timestamp"));
}

#[test]
fn warns_about_overlaps_without_failing() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("in.srt"),
        format!("{SAMPLE}\n2\n00:00:01,500 --> 00:00:03,000\nOverlaps\n"),
    )
    .unwrap();
    let result = run(dir.path(), &["check", "in.srt"]);
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("warning: cue 2 overlaps"));
}

#[test]
fn shifts_timestamps_and_refuses_to_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("out.srt");
    fs::write(dir.path().join("in.srt"), SAMPLE).unwrap();
    assert!(
        run(
            dir.path(),
            &["shift", "in.srt", "--offset-ms", "-350", "-o", "out.srt"]
        )
        .status
        .success()
    );
    let expected = "1\n00:00:00,650 --> 00:00:01,650\nHello\n\n";
    assert_eq!(fs::read_to_string(&output).unwrap(), expected);
    assert!(
        !run(
            dir.path(),
            &["shift", "in.srt", "--offset-ms=1000", "-o", "out.srt"]
        )
        .status
        .success()
    );
    assert_eq!(fs::read_to_string(output).unwrap(), expected);
}

#[test]
fn shift_below_zero_leaves_output_absent() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("in.srt"), SAMPLE).unwrap();
    let result = run(
        dir.path(),
        &["shift", "in.srt", "--offset-ms=-1001", "-o", "out.srt"],
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("cue 1"));
    assert!(!dir.path().join("out.srt").exists());
}

#[test]
fn rejects_reversed_ranges_and_out_of_order_cues() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.srt");
    for (timing, diagnostic) in [
        (
            "00:00:03,000 --> 00:00:02,000",
            "end timestamp precedes start",
        ),
        (
            "00:00:00,100 --> 00:00:02,000",
            "start timestamp precedes the previous cue",
        ),
    ] {
        fs::write(&input, format!("{SAMPLE}\n2\n{timing}\nSecond cue\n")).unwrap();
        let result = run(dir.path(), &["check", "in.srt"]);
        assert!(!result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains("cue 2") && stderr.contains(diagnostic));
    }
}
