use thermos::persistence::{REGRESSION, REVERSED, WINTER_WALL, decode, encode, load, write_file};
use thermos::reports::{csv, html};

#[test]
fn all_examples_round_trip_and_write_without_unconfirmed_overwrite() {
    let directory = tempfile::tempdir().unwrap();
    for (index, sample) in [REGRESSION, WINTER_WALL, REVERSED].into_iter().enumerate() {
        let project = decode(sample).unwrap();
        let saved = encode(&project).unwrap();
        assert_eq!(decode(&saved).unwrap(), project);
        let path = directory.path().join(format!("project-{index}.json"));
        write_file(&path, &saved, false).unwrap();
        assert!(write_file(&path, b"different bytes", false).is_err());
        assert_eq!(load(&path).unwrap(), project);
        let mut edited = project.clone();
        edited.name.push_str(" (edited)");
        edited.layers[0].thickness_m = 0.1_f64.next_up();
        write_file(&path, &encode(&edited).unwrap(), true).unwrap();
        assert_eq!(load(&path).unwrap(), edited);
    }
}

#[test]
fn bad_version_malformed_invalid_and_oversize_projects_fail() {
    assert!(
        decode(br#"{"schema_version":400,"project":{}}"#)
            .unwrap_err()
            .0
            .contains("Unsupported")
    );
    assert!(decode(b"not JSON").is_err());
    assert!(decode(&vec![b' '; 2 * 1024 * 1024 + 1]).is_err());
    let mut project = decode(REGRESSION).unwrap();
    project.layers[0].thickness_m = 0.0;
    assert!(encode(&project).is_err());
    let rewritten = std::str::from_utf8(REGRESSION)
        .unwrap()
        .replace("\"area_m2\": 2", "\"area_m2\": 0");
    assert!(decode(rewritten.as_bytes()).is_err());
}

#[test]
fn csv_values_interfaces_and_user_text_are_safe_and_parseable() {
    let mut project = decode(REGRESSION).unwrap();
    project.name = "=1+1".into();
    project.layers[0].name = "Quoted, \"board\"".into();
    project.alternatives[0].name = "@alternative".into();
    let report = csv(&project).unwrap();
    assert!(report.starts_with("\u{feff}scenario,section,item,quantity,value,unit\r\n"));
    assert!(report.contains("\"'=1+1\""));
    assert!(report.contains("\"'@alternative\""));
    assert!(report.contains("Quoted, \"\"board\"\""));
    assert!(
        report.contains("\"Baseline\",\"results\",\"\",\"Signed heat transfer rate\",\"20\",\"W\"")
    );
    assert!(report.contains("\"Layers 1 / 2\",\"Temperature\",\"24\",\"°C\""));
    let reverse_report = csv(&decode(REVERSED).unwrap()).unwrap();
    assert!(
        reverse_report
            .lines()
            .any(|line| line.contains("\"Signed heat flux\",\"-"))
    );
}

#[test]
fn printable_html_has_escaped_names_profiles_comparisons_and_limits() {
    let mut project = decode(REGRESSION).unwrap();
    project.name = "Wall <script>\"&".into();
    let report = html(&project).unwrap();
    assert!(report.starts_with("<!doctype html>"));
    assert!(report.contains("Wall &lt;script&gt;&quot;&amp;"));
    assert!(!report.contains("<script>"));
    assert!(report.contains("<polyline"));
    assert!(report.contains("@media print"));
    assert!(report.contains("Add 60 mm EPS"));
    assert!(report.contains("24</td>"));
    assert!(report.contains("safety-critical"));
    assert!(report.contains("Simple payback"));
    let alternative = project.alternatives[0].clone();
    project.alternatives = vec![alternative; 5];
    let long_report = html(&project).unwrap();
    assert_eq!(long_report.matches("<th>Baseline</th>").count(), 2);
    assert_eq!(long_report.matches("<th>Add 60 mm EPS</th>").count(), 5);
}
