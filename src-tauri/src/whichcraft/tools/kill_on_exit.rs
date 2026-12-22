//! Ties a helper process to this app, so it does not keep working after the app is gone.

use std::process::Child;

/// While this is held, `child` and everything it starts end when this app ends, however it ends:
/// Windows closes the job handle with the process, and closing it kills what is in the job.
///
/// Dropping it early kills the child too, so an early return never leaves one behind; call
/// `release` once the child has finished.
pub struct KillOnExit {
    #[cfg(windows)]
    job: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl KillOnExit {
    pub fn attach(child: &Child) -> std::io::Result<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let this = Self { job };
        this.set_limits(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)?;
        if unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(this)
    }

    /// Lets anything the finished child left running (such as a shared daemon) carry on.
    pub fn release(self) {
        let _ = self.set_limits(0);
    }

    fn set_limits(&self, flags: u32) -> std::io::Result<()> {
        use windows_sys::Win32::System::JobObjects::{
            JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        };
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = flags;
        let ok = unsafe {
            SetInformationJobObject(
                self.job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                std::mem::size_of_val(&info) as u32,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for KillOnExit {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.job) };
    }
}

#[cfg(not(windows))]
impl KillOnExit {
    pub fn attach(_child: &Child) -> std::io::Result<Self> {
        Ok(Self {})
    }

    pub fn release(self) {}
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::whichcraft::tools::background::background_command;
    use std::time::{Duration, Instant};

    fn long_running() -> Child {
        background_command("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn closing_the_job_as_an_exiting_app_does_ends_the_child() {
        let mut child = long_running();
        let job = KillOnExit::attach(&child).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        let started = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(started.elapsed() < Duration::from_secs(5), "still running");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_released_job_leaves_running_processes_alone() {
        let mut child = long_running();
        KillOnExit::attach(&child).unwrap().release();
        std::thread::sleep(Duration::from_millis(300));
        let still_running = child.try_wait().unwrap().is_none();
        let _ = child.kill();
        let _ = child.wait();
        assert!(still_running);
    }
}
