//! Running a program that must not outlive this process.
//!
//! Most programs that Nelix talks to stop when their input ends. One that listens on a port doesn't
//! notice, so the system has to stop it, even if Nelix crashes or is killed.

pub use imp::*;

#[cfg(unix)]
mod imp {
    use super::super::{ProcessGroup, lead_new_group};
    use std::{ffi::OsStr, io, path::Path, process::Command};

    /// Waits for the end of the input, which comes when the other end of the pipe is closed for any
    /// reason, and then kills the whole group. The shell lets go of the output, so that the output
    /// ends with the program.
    const WATCH: &str = r#""$@" & exec >&- 2>&-; read -r line; kill -KILL 0"#;

    /// A command that runs `program` until its input is closed. The input must be a pipe, and isn't
    /// passed on to the program. Attach a [`Tether`] to the child.
    pub fn tethered(program: &Path, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", WATCH, "sh"]).arg(program).args(args);
        lead_new_group(&mut command);
        command
    }

    /// Kills a program started with [`tethered`], and everything it started, when it is dropped.
    /// Drop it before the child is waited for, because the system may reuse the ID after that.
    #[derive(Debug)]
    pub struct Tether(ProcessGroup);

    impl Tether {
        pub fn attach(child: u32) -> io::Result<Self> {
            let group = ProcessGroup::led_by(child).ok_or(io::ErrorKind::InvalidInput)?;
            Ok(Self(group))
        }

        pub fn kill(&self) {
            self.0.kill();
        }
    }

    impl Drop for Tether {
        fn drop(&mut self) {
            self.kill();
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::{
        ffi::OsStr,
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        path::Path,
        process::Command,
    };
    use windows_sys::Win32::System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject, TerminateJobObject,
        },
        Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE},
    };

    /// A command that runs `program`. Attach a [`Tether`] to the child right after starting it.
    pub fn tethered(program: &Path, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Command {
        let mut command = Command::new(program);
        command.args(args);
        command
    }

    /// Kills a program, and everything it starts from now on, when it is dropped. The system closes
    /// the handle if this process ends in another way, which does the same.
    #[derive(Debug)]
    pub struct Tether(OwnedHandle);

    impl Tether {
        pub fn attach(child: u32) -> io::Result<Self> {
            // SAFETY: Both pointers may be null, for a job without a name or special access rights.
            let job = owned(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) })?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: The handle is open, and the pointer and size describe `limits`.
            check(unsafe {
                SetInformationJobObject(
                    job.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of_val(&limits) as u32,
                )
            })?;
            // SAFETY: This takes no pointers.
            let process =
                owned(unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, child) })?;
            // SAFETY: Both handles are open.
            check(unsafe {
                AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle())
            })?;
            Ok(Self(job))
        }

        pub fn kill(&self) {
            // SAFETY: The handle is open.
            unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
        }
    }

    fn owned(handle: windows_sys::Win32::Foundation::HANDLE) -> io::Result<OwnedHandle> {
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: The handle was just opened, and nothing else closes it.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    fn check(result: i32) -> io::Result<()> {
        if result == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod test {
    use super::*;
    use std::{
        io::Read,
        path::Path,
        process::{Child, ChildStdout, Stdio},
        time::{Duration, Instant},
    };

    /// Starts a program that ignores its input and has a child of its own.
    fn start() -> (Child, Tether, ChildStdout) {
        let script = "sleep 60 & echo started; wait";
        let mut child = tethered(Path::new("sh"), ["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let tether = Tether::attach(child.id()).unwrap();
        let mut stdout = child.stdout.take().unwrap();
        stdout.read_exact(&mut [0; 8]).unwrap();
        (child, tether, stdout)
    }

    /// Every process of the program holds its output, so that ends only once all are gone.
    fn assert_ends(mut stdout: ChildStdout) {
        let start = Instant::now();
        stdout.read_to_end(&mut Vec::new()).unwrap();
        assert!(start.elapsed() < Duration::from_secs(30));
    }

    #[test]
    fn a_program_ends_when_its_tether_is_dropped() {
        let (mut child, tether, stdout) = start();
        drop(tether);
        assert_ends(stdout);
        child.wait().unwrap();
    }

    /// The system closes the pipe if the editor is killed, when nothing is dropped.
    #[test]
    fn a_program_ends_when_the_pipe_to_it_is_closed() {
        let (mut child, tether, stdout) = start();
        drop(child.stdin.take());
        assert_ends(stdout);
        drop(tether);
        child.wait().unwrap();
    }

    #[test]
    fn the_output_ends_with_the_program() {
        let mut child = tethered(Path::new("true"), [""; 0])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let tether = Tether::attach(child.id()).unwrap();
        assert_ends(child.stdout.take().unwrap());
        drop(tether);
        child.wait().unwrap();
    }
}
