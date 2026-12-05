//! Windows service wakes. Host fd doorbells are unsupported; MMIO doorbells wake the event.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};
pub(crate) type OwnedFd = OwnedHandle;
pub(crate) type RawFd = i32;
pub(crate) trait AsRawFd {
    fn as_raw_fd(&self) -> RawFd;
}
impl AsRawFd for OwnedHandle {
    fn as_raw_fd(&self) -> RawFd {
        self.as_raw_handle() as isize as i32
    }
}
#[derive(Debug)]
pub(crate) struct Wake(OwnedHandle);
impl Wake {
    pub(crate) fn new() -> Option<Self> {
        // SAFETY: unnamed auto-reset event, initially unsignalled, owned by this value.
        let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        if h.is_null() {
            None
        } else {
            Some(Self(unsafe { OwnedHandle::from_raw_handle(h) }))
        }
    }
    pub(crate) fn wake(&self) {
        unsafe {
            SetEvent(self.0.as_raw_handle());
        }
    }
    pub(crate) fn sleep(&self, _: Option<RawFd>) {
        unsafe {
            WaitForSingleObject(self.0.as_raw_handle(), INFINITE);
        }
    }
}
pub(crate) fn duplicate(_: RawFd) -> Option<OwnedFd> {
    None
}
