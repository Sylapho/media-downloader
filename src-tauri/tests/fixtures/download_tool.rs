//! Offline process fault fixture, never used by the application.
use std::{env, fs, io::{self, Write}, process, thread, time::Duration};
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let case = args.last().expect("fixture case");
    match case.as_str() {
        "flood" => { io::stderr().write_all(&vec![b'x'; 9000]).unwrap(); return; }
        "timeout" => { fs::write("started", "started").unwrap(); thread::sleep(Duration::from_secs(3)); fs::write("survived", "survived").unwrap(); return; }
        "descendant" => {
            process::Command::new(env::current_exe().unwrap()).arg("timeout").spawn().unwrap();
            thread::sleep(Duration::from_secs(3)); return;
        }
        "slow" => {
            // Long transfer with an FFmpeg-like descendant, for cancellation.
            fs::write("payload.mp4.part", b"partial").unwrap();
            process::Command::new(env::current_exe().unwrap()).arg("timeout").current_dir("..").spawn().unwrap();
            println!("__MD_DOWNLOAD__7|NA|NA|NA|NA|mp4"); io::stdout().flush().unwrap();
            thread::sleep(Duration::from_secs(3));
            fs::write("../survived-parent", "survived").unwrap();
            return;
        }
        "progress" => {
            for line in ["__MD_DOWNLOAD__0|100|NA|NA|NA|mp4", "__MD_DOWNLOAD__garbage", "__MD_DOWNLOAD__50|100|NA|25.5|2|mp4", "__MD_DOWNLOAD__100|100|NA|NA|0|mp4"] {
                println!("{line}"); io::stdout().flush().unwrap();
            }
            fs::write("payload.mp4", b"complete fixture bytes").unwrap();
        }
        "empty" => { fs::write("payload.mp4", []).unwrap(); }
        "missing" => {}
        _ => { fs::write("payload.mp4", b"complete fixture bytes").unwrap(); }
    }
    println!("__MD_DOWNLOAD__"); io::stdout().flush().unwrap();
    println!("__MD_PROCESS__");
    if case == "failed" {
        fs::write("payload.mp4.part", b"incomplete").unwrap();
        eprintln!("https://example.org/media?token=secret Cookie: secret");
        process::exit(3);
    }
    if case == "wrong-container" { fs::write("payload.exe", b"wrong").unwrap(); println!("__MD_FILE__\"payload.exe\""); }
    else if case == "outside" { println!("__MD_FILE__\"../outside.mp4\""); }
    else { println!("__MD_FILE__\"payload.mp4\""); }
    if case == "duplicate" { println!("__MD_FILE__\"payload.mp4\""); }
    if case == "late-failure" { process::exit(4); }
}
