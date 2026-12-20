use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};

fn ffmpeg(args: &[&str], input: Option<&[u8]>) -> Vec<u8> {
    let mut child = Command::new(env::args_os().nth(1).expect("pass ffmpeg.exe path"))
        .args(["-hide_banner", "-loglevel", "verbose", "-xerror"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch FFmpeg");
    let mut pipe = child.stdin.take().unwrap();
    let output = std::thread::scope(|s| {
        let writer = s.spawn(move || pipe.write_all(input.unwrap_or_default()));
        let result = child.wait_with_output().unwrap();
        let log = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{log}");
        writer.join().unwrap().unwrap();
        for line in log
            .lines()
            .filter(|l| {
                l.contains("cuvid") || l.contains("GeForce") || l.contains("frames decoded")
            })
            .take(20)
        {
            eprintln!("{line}");
        }
        result.stdout
    });
    output
}
fn main() {
    let stream = ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=1280x720:rate=30",
            "-frames:v",
            "60",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
            "-f",
            "h264",
            "pipe:1",
        ],
        None,
    );
    let decode = |mut args: Vec<&str>, filter: &'static str| {
        args.extend([
            "-f",
            "h264",
            "-i",
            "pipe:0",
            "-vf",
            filter,
            "-fps_mode",
            "passthrough",
            "-f",
            "framehash",
            "-hash",
            "sha256",
            "pipe:1",
        ]);
        String::from_utf8(ffmpeg(&args, Some(&stream)))
            .unwrap()
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| {
                let fields: Vec<_> = l.split(',').map(str::trim).collect();
                assert_eq!(fields[4], "1382400");
                assert_eq!(fields[5].len(), 64);
                fields[5].to_owned()
            })
            .collect::<Vec<_>>()
    };
    let gpu = decode(
        vec![
            "-hwaccel",
            "cuda",
            "-hwaccel_output_format",
            "cuda",
            "-c:v",
            "h264_cuvid",
        ],
        "hwdownload,format=nv12",
    );
    let cpu = decode(vec!["-hwaccel", "none", "-c:v", "h264"], "format=nv12");
    assert_eq!(gpu.len(), 60);
    assert_eq!(cpu.len(), 60);
    for (i, (a, b)) in gpu.iter().zip(&cpu).enumerate() {
        assert_eq!(a, b, "frame {i}");
    }
    assert_ne!(gpu[0], gpu[59]);
    println!(
        "PASS 60/60 NV12 SHA256 matches, {} H264 bytes, first {}",
        stream.len(),
        gpu[0]
    );
}
