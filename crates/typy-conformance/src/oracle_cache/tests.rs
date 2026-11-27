use camino::Utf8PathBuf;

use super::{files_of, read, write};
use crate::observation::Observation;

fn temporary() -> (tempfile::TempDir, Utf8PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = Utf8PathBuf::from_path_buf(directory.path().to_owned()).unwrap();
    (directory, path)
}

#[test]
fn a_kept_observation_reads_back_the_same() {
    let (_kept, directory) = temporary();
    for observation in [
        Observation {
            stdout: "one\ntwo\n".to_owned(),
            status: Some(1),
            last_error_line: "ValueError: bad".to_owned(),
        },
        Observation {
            stdout: String::new(),
            status: None,
            last_error_line: String::new(),
        },
    ] {
        write(&directory, "entry", &observation);
        assert_eq!(read(&directory.join("entry")), Some(observation));
    }
}

#[test]
fn a_missing_or_damaged_entry_reads_as_none() {
    let (_kept, directory) = temporary();
    assert_eq!(read(&directory.join("absent")), None);
    std::fs::write(directory.join("damaged"), "x\n").unwrap();
    assert_eq!(read(&directory.join("damaged")), None);
    std::fs::write(directory.join("status"), "seven\n\nout").unwrap();
    assert_eq!(read(&directory.join("status")), None);
}

#[test]
fn a_test_of_several_modules_is_all_its_files() {
    let (_kept, root) = temporary();
    let case = root.join("MOD-01_two_modules");
    std::fs::create_dir(&case).unwrap();
    std::fs::write(case.join("main.py"), "import tools\n").unwrap();
    std::fs::write(case.join("tools.py"), "X = 1\n").unwrap();
    let names: Vec<String> = files_of(&case.join("main.py"))
        .unwrap()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["main.py", "tools.py"]);
    std::fs::write(root.join("alone.py"), "print(1)\n").unwrap();
    assert_eq!(files_of(&root.join("alone.py")).unwrap().len(), 1);
}
