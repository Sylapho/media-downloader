use super::*;
use crate::url_policy::tests::PublicDns;
use crate::{
    dependencies::{DependencyError, LocalExecutables},
    extractor::YtDlpExtractor,
    process::{ProcessError, ProcessOutput, ProcessRequest},
};
use std::{path::PathBuf, sync::Mutex, time::Duration};

const MEDIA: &[u8] = include_bytes!("../../tests/fixtures/media.json");

struct Resolver {
    deno: bool,
    node: bool,
}

impl ExecutableResolver for Resolver {
    fn resolve(&self, tool: Tool) -> Result<PathBuf, DependencyError> {
        if tool == Tool::YtDlp
            || (tool == Tool::Deno && self.deno)
            || (tool == Tool::Node && self.node)
        {
            Ok(std::env::temp_dir()
                .join("trusted tools with spaces & literal")
                .join(format!("{}{}", tool.name(), std::env::consts::EXE_SUFFIX)))
        } else {
            Err(DependencyError {
                code: ErrorCode::NotFound,
                message: "not installed".into(),
            })
        }
    }
}

struct Runner {
    deno_version: &'static str,
    node_version: &'static str,
    warning: &'static str,
    success: bool,
    requests: Mutex<Vec<ProcessRequest>>,
}

impl Default for Runner {
    fn default() -> Self {
        Self {
            deno_version: "deno 2.3.0 (stable, release)\nv8 13.5\ntypescript 5.8",
            node_version: "v22.0.0",
            warning: "",
            success: true,
            requests: Mutex::new(vec![]),
        }
    }
}

impl ProcessRunner for Runner {
    async fn run(&self, request: ProcessRequest) -> Result<ProcessOutput, ProcessError> {
        let name = request.program.file_stem().unwrap().to_str().unwrap();
        let result = match name {
            "deno" | "node" => {
                assert_eq!(request.args, ["--version"]);
                assert_eq!(request.timeout, Duration::from_secs(5));
                assert_eq!(request.stdout_limit, 16 * 1024);
                assert_eq!(request.stderr_limit, 16 * 1024);
                Ok(ProcessOutput {
                    success: true,
                    stdout: if name == "deno" {
                        self.deno_version
                    } else {
                        self.node_version
                    }
                    .as_bytes()
                    .to_vec(),
                    stderr: vec![],
                })
            }
            "yt-dlp" => Ok(ProcessOutput {
                success: self.success,
                stdout: MEDIA.to_vec(),
                stderr: self.warning.as_bytes().to_vec(),
            }),
            _ => panic!("unexpected executable"),
        };
        self.requests.lock().unwrap().push(request);
        result
    }
}

#[tokio::test]
async fn offline_runtime_matrix_only_enables_a_verified_absolute_runtime() {
    for (deno, node, expected) in [
        (false, false, None),
        (true, false, Some(Tool::Deno)),
        (false, true, Some(Tool::Node)),
        (true, true, Some(Tool::Deno)),
    ] {
        let resolver = Resolver { deno, node };
        let runner = Runner::default();
        // A non-JS extractor must still work without any runtime or pnpm/Node.
        let media = YtDlpExtractor::new(&runner, &resolver)
            .with_dns(&PublicDns)
            .extract("https://media.example.org/watch")
            .await
            .unwrap();
        assert_eq!(media.id, "sample-video");
        let requests = runner.requests.lock().unwrap();
        assert_eq!(requests.len(), 1 + usize::from(deno) + usize::from(node));
        let args = &requests.last().unwrap().args;
        assert!(args.contains(&"--no-remote-components".into()));
        let cleared = args
            .iter()
            .position(|arg| arg == "--no-js-runtimes")
            .unwrap();
        if let Some(tool) = expected {
            let enabled = args.iter().position(|arg| arg == "--js-runtimes").unwrap();
            assert!(cleared < enabled);
            assert_eq!(
                args[enabled + 1],
                format!(
                    "{}:{}",
                    tool.name(),
                    resolver.resolve(tool).unwrap().display()
                )
            );
            assert_eq!(args.iter().filter(|arg| *arg == "--js-runtimes").count(), 1);
        } else {
            assert!(!args.contains(&"--js-runtimes".into()));
        }
        assert!(!args.contains(&"node".into()));
        assert!(!args.contains(&"--remote-components".into()));
    }
}

#[tokio::test]
async fn old_or_malformed_deno_falls_back_to_supported_node() {
    for deno_version in ["deno 2.2.9", "deno 2.3.0-rc.1", "v24.0.0", "raw secret"] {
        let runner = Runner {
            deno_version,
            ..Runner::default()
        };
        let selection = select_runtime(
            &runner,
            &Resolver {
                deno: true,
                node: true,
            },
        )
        .await
        .unwrap();
        assert!(selection.argument.unwrap().starts_with("node:"));
    }
}

#[tokio::test]
async fn absent_and_unsupported_runtimes_have_distinct_sanitized_errors_even_on_success() {
    for (deno, node, expected) in [
        (false, false, ExtractionErrorCode::RuntimeRequired),
        (true, false, ExtractionErrorCode::RuntimeUnsupported),
        (false, true, ExtractionErrorCode::RuntimeUnsupported),
        (true, true, ExtractionErrorCode::RuntimeUnsupported),
    ] {
        let runner = Runner {
            deno_version: "deno 2.2.9",
            node_version: "v21.9.0",
            warning: "WARNING: No supported JavaScript runtime could be found. token=private-secret https://example.org/signed",
            ..Runner::default()
        };
        let error = YtDlpExtractor::new(&runner, &Resolver { deno, node })
            .with_dns(&PublicDns)
            .extract("https://www.youtube.com/watch?v=fixture")
            .await
            .unwrap_err();
        assert_eq!(error.code, expected);
        assert!(!error.message.contains("private-secret"));
        assert!(!error.message.contains("signed"));
        assert!(error.message.contains("Deno"));
        assert!(error.message.contains("Node"));
    }
}

#[tokio::test]
async fn invalid_runtime_overrides_fail_closed_without_running_yt_dlp() {
    for tool in [Tool::Deno, Tool::Node] {
        for path in [
            PathBuf::new(),
            PathBuf::from("relative.exe"),
            std::env::temp_dir().join("runtime.CMD"),
            std::env::temp_dir().join("runtime.bat"),
            PathBuf::from("\"C:\\runtime.exe\""),
            std::env::temp_dir(),
        ] {
            let mut paths = [None, None, None, None, None];
            paths[if tool == Tool::Deno { 3 } else { 4 }] = Some(path);
            let resolver = LocalExecutables {
                paths,
                search_path: vec![],
            };
            let runner = Runner::default();
            let error = select_runtime(&runner, &resolver).await.err().unwrap();
            assert_eq!(error.code, ExtractionErrorCode::RuntimeInvalidConfiguration);
            assert!(runner.requests.lock().unwrap().is_empty());
            assert!(error.message.contains(tool.environment_variable()));
        }
    }
}

#[tokio::test]
async fn explicit_unusable_runtime_is_not_silently_ignored() {
    struct FailingRunner;
    impl ProcessRunner for FailingRunner {
        async fn run(&self, request: ProcessRequest) -> Result<ProcessOutput, ProcessError> {
            assert_eq!(request.args, ["--version"]);
            Err(ProcessError::Failed("token=private-secret".into()))
        }
    }
    for tool in [Tool::Deno, Tool::Node] {
        let mut paths = [None, None, None, None, None];
        paths[if tool == Tool::Deno { 3 } else { 4 }] =
            Some(std::env::temp_dir().join("missing runtime.exe"));
        let error = select_runtime(
            &FailingRunner,
            &LocalExecutables {
                paths,
                search_path: vec![],
            },
        )
        .await
        .err()
        .unwrap();
        assert_eq!(error.code, ExtractionErrorCode::RuntimeInvalidConfiguration);
        assert!(!error.message.contains("private-secret"));
    }
}

#[tokio::test]
async fn ejs_failures_are_distinct_from_runtime_errors_and_do_not_leak_diagnostics() {
    for success in [false, true] {
        for warning in [
            "WARNING: [jsc:deno] No usable challenge solver lib script available token=secret",
            "WARNING: yt-dlp-ejs is not installed https://example.org/?token=secret",
            "WARNING: Challenge solver lib script version 0.1.0 is not supported token=secret",
            "WARNING: Hash mismatch on challenge solver lib script token=secret",
            "WARNING: [jsc] Remote component challenge solver script (node) was skipped. It may be required to solve JS challenges. You can enable the download with --remote-components ejs:github token=secret",
            "WARNING: [jsc] Remote components NPM package (deno) and challenge solver script (deno) were skipped. These may be required to solve JS challenges token=secret",
        ] {
            let runner = Runner {
                success,
                warning,
                ..Runner::default()
            };
            let error = YtDlpExtractor::new(
                &runner,
                &Resolver {
                    deno: true,
                    node: false,
                },
            )
            .with_dns(&PublicDns)
            .extract("https://www.youtube.com/watch?v=fixture")
            .await
            .unwrap_err();
            assert_eq!(error.code, ExtractionErrorCode::EjsRequired);
            assert!(error.message.contains("official yt-dlp"));
            assert!(!error.message.contains("secret"));
            assert!(!error.message.contains("https://example.org"));
        }
    }
}

#[tokio::test]
async fn unrelated_warnings_with_a_guide_link_do_not_become_runtime_failures() {
    let runner = Runner {
        warning:
            "WARNING: Some formats were skipped; guide https://github.com/yt-dlp/yt-dlp/wiki/EJS",
        ..Runner::default()
    };
    assert!(YtDlpExtractor::new(
        &runner,
        &Resolver {
            deno: true,
            node: false
        }
    )
    .with_dns(&PublicDns)
    .extract("https://media.example.org/watch")
    .await
    .is_ok());
}
