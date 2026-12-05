//! Windows host services: clocks, threads, section-backed VM views, IOSurface stand-ins,
//! pointer imports and Win32 Vulkan surface extensions. Guest RAM sections are registered
//! while a device lives; aliases map their pages with MapViewOfFile3 placeholders.

mod clock;
mod files;
mod hints;
mod import;
mod lease;
mod surface;
mod threads;
mod vm;
use ash::vk;
pub use clock::WindowsClock;
pub(crate) use import::*;
pub use lease::{GuestMemoryLease, lease_guest_memory};
use metal2vulkan_runtime as rt;
use std::ffi::CStr;
pub use surface::{WindowsSurface, WindowsSurfaces};
pub(crate) use surface::{
    base_views_pages, own_alias, plane_at, plane_shape, recorded_mut, surface_memory_hold,
    ycbcr_matrix,
};
pub use threads::WindowsThreads;
pub(crate) use vm::allocate_aliasable;
pub use vm::{RegionMemory, WindowsVm};
pub(crate) fn allocate_zeros(
    len: u64,
) -> Result<reims_vgpu_core::host::HostPtr, reims_vgpu_core::platform::os::vm::KernReturn> {
    allocate_aliasable(len)
}
#[cfg(test)]
pub(crate) use vm::tests::{PAGE, mapped, writable};
/// The instance's surface extensions a display's window may present over, besides
/// `VK_KHR_surface`, each asked for where the loader lists it (`crate::os`'s `wsi`): Wayland's,
/// XCB's and Xlib's, so a window opens over whichever the window library picks.
pub(crate) const WINDOW_SURFACE_EXTENSIONS: [&CStr; 1] = [ash::khr::win32_surface::NAME];

/// The device extensions a window's swapchain needs besides `VK_KHR_swapchain`: none.
pub(crate) const WINDOW_DEVICE_EXTENSIONS: [&CStr; 0] = [];

/// The Vulkan loader, opened by its usual name, as the runtime opens it.
pub(crate) fn open_loader() -> Result<ash::Entry, ash::LoadingError> {
    // SAFETY: opening the loader runs its initialization, and it is kept open while the entry
    // lives.
    unsafe { ash::Entry::load() }
}

/// What fetches a swapchain image's drawable ahead of its frame: nothing here, where an image's
/// memory is the driver's own once it is acquired (`crate::swapchain`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Drawables {}

impl Drawables {
    /// None on Linux.
    pub(crate) fn load(_raw: &rt::Device) -> Option<Drawables> {
        None
    }

    /// Never called: there is no value.
    ///
    /// # Safety
    ///
    /// None needed.
    pub(crate) unsafe fn fetch(&self, _image: vk::Image) -> bool {
        match *self {}
    }
}

/// The clocks.
pub type OsClock = WindowsClock;
/// The threads.
pub type OsThreads = WindowsThreads;
/// Mach VM's calls.
pub type OsVm = WindowsVm;
/// An IOSurface: the stand-in's, one reference.
pub type OsSurface = WindowsSurface;
/// IOSurface creation: the stand-in's.
pub type OsSurfaces = WindowsSurfaces;

/// No process-wide OS setup is required on Windows.
pub fn install_process_services() {}

/// The registry ID the platform answers for the runtime's default device in place of its own:
/// none, as there is no Metal here to ask, so the runtime's own stands.
pub fn default_registry_id() -> Option<u64> {
    None
}

/// The GPU core count Metal answers for the device [`default_registry_id`] names: none, as there
/// is no Metal here to ask.
pub fn default_gpu_core_count() -> Option<u64> {
    None
}

/// The feature profile and FP configs Metal answers for the device [`default_registry_id`]
/// names: none, as there is no Metal here to ask.
pub fn default_driver_sizes() -> [Option<u64>; 4] {
    [None; 4]
}
