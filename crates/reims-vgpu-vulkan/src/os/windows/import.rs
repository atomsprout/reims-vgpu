//! Pointer imports on Windows. Read-only pages are copied by the runtime and never imported.
use metal2vulkan_runtime as rt;
use std::ptr::NonNull;
pub(crate) const TWINS_READ_ONLY: bool = false;
pub(crate) const COPIES_READ_ONLY: bool = true;
#[derive(Debug)]
pub(crate) struct ImportView {
    at: NonNull<u8>,
    read_only: bool,
}
// SAFETY: an address only; the caller holds its mapping for the runtime's lifetime.
unsafe impl Send for ImportView {}
// SAFETY: shared access only returns the address and permission snapshot.
unsafe impl Sync for ImportView {}
impl ImportView {
    pub(crate) fn at(&self) -> NonNull<u8> {
        self.at
    }
    pub(crate) fn read_only(&self) -> bool {
        self.read_only
    }
    pub(crate) fn twinned(&self) -> bool {
        false
    }
    pub(crate) fn vouched(&self) -> bool {
        false
    }
    pub(crate) fn release(
        self,
        _: NonNull<u8>,
        inner: Option<rt::Deallocator>,
    ) -> (Option<rt::Deallocator>, Option<rt::KeepAlive>) {
        (inner, None)
    }
}
pub(crate) fn import_view(at: NonNull<u8>, length: u64, _: bool) -> ImportView {
    let first = at.as_ptr().addr() as u64;
    let writable = first
        .checked_add(length)
        .is_some_and(|end| super::vm::regions_allow(first, end, 1));
    ImportView {
        at,
        read_only: !writable,
    }
}
/// # Safety
/// The caller satisfies `rt::HostMemory::new` and retains the mapping until all imports end.
pub(crate) unsafe fn host_memory(at: NonNull<u8>, _: bool) -> rt::HostMemory {
    // SAFETY: the caller's contract. The runtime independently checks write permission.
    unsafe { rt::HostMemory::new(at) }
}
/// # Safety
/// As for `host_memory`; Windows always checks permissions, even when vouched.
pub(crate) unsafe fn host_memory_vouched(at: NonNull<u8>, logged: bool, _: bool) -> rt::HostMemory {
    unsafe { host_memory(at, logged) }
}
pub(crate) fn dma_buf_refusal() -> Option<String> {
    None
}
pub(crate) fn shown_at(at: NonNull<u8>) -> NonNull<u8> {
    at
}
