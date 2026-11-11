//! Coverage origins follow loader provenance even when a user filename
//! matches the synthetic program-handle source label.
use honk0::codegen::coverage::SourceCoverage;
use honk0::runner::check_files_parse;
use std::path::{Path, PathBuf};

struct Scratch {
    path: PathBuf,
    previous: PathBuf,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.previous).expect("restore working directory");
        std::fs::remove_dir_all(&self.path).expect("remove scratch directory");
    }
}

// This integration-test executable has one test, so changing its working
// directory cannot affect another test. A bare relative source name is needed
// to exercise the collision through the real loader.
#[test]
fn coverage_distinguishes_user_and_generated_sources() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let scratch = Scratch {
        path: std::env::temp_dir().join(format!("honk-coverage-origin-{}", std::process::id())),
        previous: std::env::current_dir().unwrap(),
    };
    std::fs::create_dir(&scratch.path).unwrap();
    std::env::set_current_dir(&scratch.path).unwrap();
    std::fs::write("__programs__", "fn probe() -> i64 { 53 }\n").unwrap();
    let (_, user) = check_files_parse(&[PathBuf::from("__programs__")], &[repo.join("stdlib")])
        .expect("parse user source");
    assert!(user.diagnostics.is_empty(), "{:?}", user.diagnostics);
    let user_manifest = SourceCoverage::inventory(&user).manifest();
    assert!(
        user_manifest.contains(
            "\"file\":\"__programs__\",\"line\":1,\"column\":1,\"kind\":\"function\",\"emitted\":false,\"origin\":\"runtime\""
        ),
        "user function must remain runtime code: {user_manifest}"
    );
    assert!(!user_manifest.contains("\"origin\":\"generated\""));

    std::fs::write(
        "__programs__",
        "program worker() / {} {}\nfn probe() -> i64 { 83 }\nprogram main() / {} {}\n",
    )
    .unwrap();
    let (_, combined) = check_files_parse(&[PathBuf::from("__programs__")], &[repo.join("stdlib")])
        .expect("parse colliding source labels");
    assert!(
        combined.diagnostics.is_empty(),
        "{:?}",
        combined.diagnostics
    );
    let combined_manifest = SourceCoverage::inventory(&combined).manifest();
    assert!(
        combined_manifest.contains(
            "\"file\":\"__programs__\",\"line\":2,\"column\":1,\"kind\":\"function\",\"emitted\":false,\"origin\":\"runtime\""
        ),
        "user probe must keep its own coverage site: {combined_manifest}"
    );
    assert!(combined_manifest.contains("\"origin\":\"generated\""));

    std::fs::write(
        "entry.src",
        "program worker() / {} {}\nprogram main() / {} {}\n",
    )
    .unwrap();
    let (_, generated) = check_files_parse(&[PathBuf::from("entry.src")], &[repo.join("stdlib")])
        .expect("parse program handles");
    assert!(
        generated.diagnostics.is_empty(),
        "{:?}",
        generated.diagnostics
    );
    let generated_manifest = SourceCoverage::inventory(&generated).manifest();
    let handles: Vec<_> = generated_manifest
        .split("},{")
        .filter(|site| site.contains("\"file\":\"<programs>\""))
        .collect();
    assert!(!handles.is_empty(), "generated handle sites must exist");
    assert!(
        handles
            .iter()
            .all(|site| site.contains("\"origin\":\"generated\""))
    );
    assert!(generated_manifest.contains("\"origin\":\"runtime\""));
}
