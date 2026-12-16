use std::{
    env,
    io::{self, Write},
    process, thread,
    time::Duration,
};

fn main() {
    let executable = env::current_exe().unwrap();
    let name = executable.file_stem().unwrap().to_str().unwrap();
    let args: Vec<_> = env::args().skip(1).collect();
    match name {
        "metadata" => {
            let boundary = args
                .iter()
                .position(|arg| arg == "--")
                .expect("URL terminator required");
            assert_eq!(args.len(), boundary + 2);
            assert_eq!(
                args[boundary + 1],
                "https://media.example.org/watch?v=x&text=hello;%24(calc)"
            );
            for flag in [
                "--ignore-config",
                "--no-playlist",
                "--dump-single-json",
                "--simulate",
                "--skip-download",
                "--no-cache-dir",
                "--no-js-runtimes",
                "--no-remote-components",
            ] {
                assert!(args[..boundary].iter().any(|arg| arg == flag));
            }
            if let Some(index) = args.iter().position(|arg| arg == "--js-runtimes") {
                assert!(index < boundary);
                let (runtime, path) = args[index + 1].split_once(':').unwrap();
                assert!(matches!(runtime, "deno" | "node"));
                assert!(std::path::Path::new(path).is_absolute());
                assert!(std::path::Path::new(path).is_file());
                assert!(path.contains("tools with spaces & literal"));
            }
            let fixture = include_str!("media.json").trim().strip_suffix('}').unwrap();
            println!("{fixture},\"padding\":\"{}\"}}", "x".repeat(20 * 1024));
        }
        "yt-dlp" => {
            assert_eq!(args, ["--version"]);
            println!("2026.10.01");
        }
        "ffmpeg" | "ffprobe" => {
            assert_eq!(args, ["-version"]);
            println!("{name} version 8.0.1-essentials_build");
        }
        "deno" => {
            assert_eq!(args, ["--version"]);
            println!("deno 2.3.0 (stable, release, x86_64-pc-windows-msvc)\nv8 13.5\ntypescript 5.8");
        }
        "node" => {
            assert_eq!(args, ["--version"]);
            println!("v22.0.0");
        }
        "failed" => {
            eprintln!("deliberate failure");
            process::exit(2);
        }
        "flood" => {
            io::stdout().write_all(&vec![b'x'; 100_000]).unwrap();
        }
        "stderr-flood" => {
            io::stderr().write_all(&vec![b'x'; 100_000]).unwrap();
        }
        "slow" | "cancelled" => {
            std::fs::write(
                executable.parent().unwrap().join(format!("{name}-started")),
                "started",
            )
            .unwrap();
            thread::sleep(Duration::from_secs(2));
            std::fs::write(
                executable
                    .parent()
                    .unwrap()
                    .join(format!("{name}-completed")),
                "survived",
            )
            .unwrap();
        }
        _ => process::exit(3),
    }
}
