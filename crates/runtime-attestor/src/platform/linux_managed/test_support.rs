use std::{
    env,
    os::unix::fs::MetadataExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::AttachedProcessWitnessError;

/// Shell image with one hard link. The copy stays mapped until this value drops.
pub(super) struct IdleProgram {
    path: PathBuf,
    inode: u64,
    _directory: Option<tempfile::TempDir>,
}

const REQUIRE_NATIVE_ENVIRONMENT: &str = "REWRITE_ATTESTOR_REQUIRE_NATIVE";

pub(super) fn uncontrolled_access_denied<T>(
    result: &Result<T, AttachedProcessWitnessError>,
) -> bool {
    !native_required()
        && matches!(
            result,
            Err(AttachedProcessWitnessError::ProcessAccessDenied)
        )
}

pub(super) fn expect_native<T>(
    result: Result<T, AttachedProcessWitnessError>,
    context: &str,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(AttachedProcessWitnessError::ProcessAccessDenied) if !native_required() => None,
        Err(error) => panic!("{context}: {error}"),
    }
}

impl IdleProgram {
    pub(super) fn unaliased_shell() -> Self {
        let shell = std::fs::canonicalize("/bin/sh").expect("resolve shell");
        let metadata = std::fs::metadata(&shell).expect("shell metadata");
        if metadata.is_file() && metadata.nlink() == 1 {
            return Self {
                path: shell,
                inode: metadata.ino(),
                _directory: None,
            };
        }
        let directory = tempfile::tempdir().expect("idle program directory");
        let path = directory.path().join("idle-shell");
        std::fs::copy(&shell, &path).expect("copy unaliased shell");
        let metadata = std::fs::metadata(&path).expect("copied shell metadata");
        assert_eq!(metadata.nlink(), 1, "copied shell must have one hard link");
        Self {
            path,
            inode: metadata.ino(),
            _directory: Some(directory),
        }
    }

    pub(super) fn spawn_blocked(&self) -> Child {
        Command::new(&self.path)
            .arg("-c")
            .arg("read _")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn idle process")
    }

    pub(super) fn wait_until_live(&self, child: &mut Child) {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            assert!(
                child
                    .try_wait()
                    .expect("read idle process status")
                    .is_none(),
                "idle process exited before its executable was live"
            );
            if std::fs::metadata(format!("/proc/{}/exe", child.id()))
                .is_ok_and(|metadata| metadata.ino() == self.inode)
            {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "idle process did not present the unaliased shell"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }
}

fn native_required() -> bool {
    match env::var(REQUIRE_NATIVE_ENVIRONMENT) {
        Ok(value) if value == "1" => true,
        Ok(value) => panic!("{REQUIRE_NATIVE_ENVIRONMENT} must be 1 when set, got {value:?}"),
        Err(env::VarError::NotPresent) => false,
        Err(env::VarError::NotUnicode(_)) => {
            panic!("{REQUIRE_NATIVE_ENVIRONMENT} must contain valid Unicode")
        }
    }
}
