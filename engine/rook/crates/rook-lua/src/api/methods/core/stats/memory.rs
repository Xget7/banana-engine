#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod macos {
    use std::mem::MaybeUninit;

    #[repr(C)]
    struct MachTaskBasicInfo {
        virtual_size: u64,
        resident_size: u64,
        resident_size_max: u64,
        user_time: [i32; 2],
        system_time: [i32; 2],
        policy: i32,
        suspend_count: i32,
    }

    const MACH_TASK_BASIC_INFO: u32 = 20;

    unsafe extern "C" {
        static mach_task_self_: u32;
        fn task_info(
            target_task: u32,
            flavor: u32,
            task_info_out: *mut i32,
            task_info_out_count: *mut u32,
        ) -> i32;
    }

    pub(crate) fn resident_bytes() -> Option<u64> {
        let mut info = MaybeUninit::<MachTaskBasicInfo>::zeroed();
        let mut count = (size_of::<MachTaskBasicInfo>() / size_of::<i32>()) as u32;
        let status = unsafe {
            task_info(
                mach_task_self_,
                MACH_TASK_BASIC_INFO,
                info.as_mut_ptr().cast(),
                &mut count,
            )
        };
        if status != 0 {
            return None;
        }
        Some(unsafe { info.assume_init() }.resident_size)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod unix {
    use std::path::Path;

    pub(crate) fn resident_bytes() -> Option<u64> {
        let files = &rook_platform::get().files;
        let status = files.read_to_string(Path::new("/proc/self/status")).ok()?;
        let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
        let kilobytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kilobytes * 1024)
    }
}

#[cfg(target_os = "macos")]
pub(super) use macos::resident_bytes;

#[cfg(all(unix, not(target_os = "macos")))]
pub(super) use unix::resident_bytes;

#[cfg(not(unix))]
pub(super) fn resident_bytes() -> Option<u64> {
    None
}
