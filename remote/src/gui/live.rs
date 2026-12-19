//! External client handoff only. Caller owns confirmation and demo-mode gating.
use remote_manager::catalogue::{host, Entry, Protocol};
use std::{
    ffi::OsString,
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::PathBuf,
    process::Command,
};
use windows_sys::Win32::System::{
    SystemInformation::GetSystemDirectoryW, Threading::CREATE_NEW_CONSOLE,
};

fn client(e: &Entry) -> Result<Command, &'static str> {
    if !host(&e.host) || e.port == Some(0) {
        return Err("Invalid host or port");
    }
    let mut buf = [0u16; 32768];
    // SAFETY: the buffer is writable for the supplied number of UTF-16 units.
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 || len >= buf.len() {
        return Err("Cannot locate Windows system directory");
    }
    let system = PathBuf::from(OsString::from_wide(&buf[..len]));
    if !system.is_absolute() {
        return Err("Invalid Windows system directory");
    }
    let mut cmd = match e.protocol {
        Protocol::Rdp => {
            let mut cmd = Command::new(system.join("mstsc.exe"));
            cmd.args(["/prompt", "/public"])
                .arg(format!("/v:{}", e.endpoint()));
            cmd
        }
        Protocol::Ssh => {
            let mut cmd = Command::new(system.join(r"OpenSSH\ssh.exe"));
            cmd.creation_flags(CREATE_NEW_CONSOLE)
                .args([
                    "-F",
                    "none",
                    "-a",
                    "-x",
                    "-o",
                    "ClearAllForwardings=yes",
                    "-o",
                    "StrictHostKeyChecking=yes",
                    "-o",
                    "UpdateHostKeys=no",
                    "-p",
                ])
                .arg(e.port.unwrap_or(22).to_string())
                .arg("--")
                .arg(&e.host)
                .env_remove("SSH_ASKPASS")
                .env_remove("SSH_ASKPASS_REQUIRE");
            cmd
        }
    };
    cmd.current_dir(system);
    Ok(cmd)
}

/// Success indicates process creation only. The external client owns authentication.
pub fn launch(e: &Entry) -> Result<(), &'static str> {
    client(e)?
        .spawn()
        .map(|_| ())
        .map_err(|_| "Cannot start Windows client")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(protocol: Protocol) -> Entry {
        Entry {
            name: "ignored".into(),
            folder: "ignored".into(),
            protocol,
            host: "2001:db8::1".into(),
            port: None,
            production: false,
        }
    }
    #[test]
    fn rdp_args() {
        let mut e = entry(Protocol::Rdp);
        let cmd = client(&e).unwrap();
        let dir = cmd.get_current_dir().unwrap();
        assert!(dir.is_absolute());
        assert_eq!(cmd.get_program(), dir.join("mstsc.exe"));
        assert!(cmd
            .get_args()
            .eq(["/prompt", "/public", "/v:[2001:db8::1]:3389"]));
        e.host = "lab.example".into();
        e.port = Some(3390);
        assert_eq!(
            client(&e).unwrap().get_args().last().unwrap(),
            "/v:lab.example:3390"
        );
    }
    #[test]
    fn ssh_args() {
        for port in [None, Some(2222)] {
            let mut e = entry(Protocol::Ssh);
            e.port = port;
            let cmd = client(&e).unwrap();
            assert_eq!(
                cmd.get_program(),
                cmd.get_current_dir().unwrap().join(r"OpenSSH\ssh.exe")
            );
            assert!(cmd.get_args().eq([
                "-F",
                "none",
                "-a",
                "-x",
                "-o",
                "ClearAllForwardings=yes",
                "-o",
                "StrictHostKeyChecking=yes",
                "-o",
                "UpdateHostKeys=no",
                "-p",
                if port.is_some() { "2222" } else { "22" },
                "--",
                "2001:db8::1"
            ]));
        }
    }
    #[test]
    fn invalid_targets() {
        for protocol in [Protocol::Rdp, Protocol::Ssh] {
            let mut e = entry(protocol);
            e.port = Some(0);
            assert!(client(&e).is_err());
            e.port = None;
            for bad in [
                "",
                "-oProxyCommand=x",
                "user@host",
                "host /admin",
                "host:22",
                "host\n",
                "127.1",
                "x&y",
            ] {
                e.host = bad.into();
                assert!(client(&e).is_err());
            }
        }
    }
}
