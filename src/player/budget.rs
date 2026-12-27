//! Windows CPU budgeting for the dedicated process started with --play.
//! No browser, desktop or pre-existing process is added by PID. WebView2
//! descendants inherit the job from this process at creation time.
use super::Profile;
use serde::{Deserialize, Serialize};
use std::mem::size_of;
use windows::{
    core::{Result, BOOL, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            JobObjects::*,
            Threading::{GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    },
};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Budget {
    #[default]
    Auto,
    High,
    Half,
    Low,
    Off,
}
impl Budget {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::High,
            Self::High => Self::Half,
            Self::Half => Self::Low,
            Self::Low => Self::Off,
            Self::Off => Self::Auto,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::High => "75%",
            Self::Half => "50%",
            Self::Low => "25%",
            Self::Off => "Off",
        }
    }
    pub fn limit(self, profile: Profile, foreground: bool) -> Option<u32> {
        match self {
            Self::Off => None,
            Self::Auto if profile != Profile::Focus => Some(10),
            Self::Auto if !foreground => Some(25),
            Self::Auto | Self::High => Some(75),
            Self::Half => Some(50),
            Self::Low => Some(25),
        }
    }
}

pub struct GameJob {
    job: HANDLE,
    applied: Option<u32>,
}
impl GameJob {
    pub fn create() -> Result<Self> {
        unsafe {
            let job = Self {
                job: CreateJobObjectW(None, PCWSTR::null())?,
                applied: None,
            };
            AssignProcessToJobObject(job.job, GetCurrentProcess())?;
            Ok(job)
        }
    }
    pub fn contains(&self, pid: u32) -> bool {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let mut member = BOOL::default();
            let result = IsProcessInJob(handle, Some(self.job), &mut member);
            let _ = CloseHandle(handle);
            result.is_ok() && member.as_bool()
        }
    }
    pub fn apply(&mut self, percent: Option<u32>) -> Result<()> {
        if percent == self.applied {
            return Ok(());
        }
        let mut info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default();
        if let Some(limit) = percent {
            info.ControlFlags =
                JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
            // Windows specifies the cap in units of 1/10,000 of CPU cycles.
            info.Anonymous.CpuRate = limit * 100;
        }
        unsafe {
            SetInformationJobObject(
                self.job,
                JobObjectCpuRateControlInformation,
                (&info as *const JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
                size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
            )?;
        }
        self.applied = percent;
        Ok(())
    }

    #[cfg(debug_assertions)]
    pub fn read_limit(&self) -> Result<Option<u32>> {
        let mut info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default();
        unsafe {
            QueryInformationJobObject(
                Some(self.job),
                JobObjectCpuRateControlInformation,
                (&mut info as *mut JOBOBJECT_CPU_RATE_CONTROL_INFORMATION).cast(),
                size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
                None,
            )?;
            Ok((info
                .ControlFlags
                .contains(JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP)
                && info
                    .ControlFlags
                    .contains(JOB_OBJECT_CPU_RATE_CONTROL_ENABLE))
            .then_some(info.Anonymous.CpuRate / 100))
        }
    }
}
impl Drop for GameJob {
    fn drop(&mut self) {
        let _ = self.apply(None);
        unsafe {
            let _ = CloseHandle(self.job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_budget_follows_only_the_game_and_respects_manual_limits() {
        use Profile::*;
        assert_eq!(Budget::Auto.limit(Focus, true), Some(75));
        assert_eq!(Budget::Auto.limit(Focus, false), Some(25));
        for foreground in [true, false] {
            for profile in [Focus, Afk, Pause] {
                if profile != Focus {
                    assert_eq!(Budget::Auto.limit(profile, foreground), Some(10));
                }
                assert_eq!(Budget::Half.limit(profile, foreground), Some(50));
                assert_eq!(Budget::Off.limit(profile, foreground), None);
            }
        }
        let mut b = Budget::Auto;
        for expected in [
            Budget::High,
            Budget::Half,
            Budget::Low,
            Budget::Off,
            Budget::Auto,
        ] {
            b = b.next();
            assert_eq!(b, expected);
        }
    }
}
