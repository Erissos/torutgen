//! Host-side PCM WAV preview. Runtime emits asset IDs and never calls platform APIs.
//! One voice per process; no mixer, streaming or positional audio is claimed.
use std::sync::Arc;
#[cfg(windows)]
#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: *mut std::ffi::c_void, flags: u32) -> i32;
}
#[derive(Default)]
pub struct Preview {
    current: Option<Arc<Vec<u8>>>,
    pub failed_plays: u64,
    pub successful_plays: u64,
}
impl Preview {
    pub fn available() -> bool {
        cfg!(windows)
    }
    pub fn play(&mut self, bytes: Arc<Vec<u8>>) -> bool {
        self.stop();
        #[cfg(windows)]
        let success = unsafe {
            PlaySoundW(
                bytes.as_ptr().cast(),
                std::ptr::null_mut(),
                0x0004 | 0x0001 | 0x0002,
            ) != 0
        };
        #[cfg(not(windows))]
        let success = false;
        if success {
            self.successful_plays += 1;
            self.current = Some(bytes);
        } else {
            self.failed_plays += 1;
        }
        success
    }
    pub fn stop(&mut self) {
        if self.current.is_some() {
            #[cfg(windows)]
            unsafe {
                PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
            }
        }
        self.current = None;
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        self.stop();
    }
}
