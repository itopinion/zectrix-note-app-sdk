use core::{alloc::Layout, ptr::NonNull};

use crate::{Error, Result, Session};

impl Session<'_> {
    /// Allocates from the instance heap. The allocation may live across callbacks.
    /// Deallocate it with a later session for the same app instance.
    pub fn allocate(&self, layout: Layout) -> Result<NonNull<u8>> {
        if layout.size() == 0 || layout.align() > 4096 {
            return Err(Error::Invalid);
        }
        if layout.size() > self.call.heap_limit as usize {
            return Err(Error::NoMemory);
        }
        backend::allocate(layout, self).ok_or(Error::NoMemory)
    }

    /// Releases memory allocated by this instance.
    ///
    /// # Safety
    ///
    /// The pointer must have come from `allocate` in this instance, have no
    /// outstanding references, and still be allocated with the same layout.
    pub unsafe fn deallocate(&self, pointer: NonNull<u8>, layout: Layout) {
        unsafe { backend::deallocate(pointer, layout, self) }
    }
}

#[cfg(target_arch = "xtensa")]
mod backend {
    use super::*;

    pub fn allocate(layout: Layout, session: &Session<'_>) -> Option<NonNull<u8>> {
        if session.call.native_alloc == 0 {
            return None;
        }
        // The native host provides this C ABI function pointer for the current callback.
        let alloc: unsafe extern "C" fn(u32, u32) -> *mut u8 =
            unsafe { core::mem::transmute(session.call.native_alloc) };
        NonNull::new(unsafe { alloc(layout.size() as u32, layout.align() as u32) })
    }

    pub unsafe fn deallocate(pointer: NonNull<u8>, _: Layout, session: &Session<'_>) {
        if session.call.native_free != 0 {
            let free: unsafe extern "C" fn(*mut u8) =
                unsafe { core::mem::transmute(session.call.native_free) };
            unsafe { free(pointer.as_ptr()) }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod backend {
    use super::*;
    use core::{ptr, sync::atomic::{AtomicUsize, Ordering}};
    use dlmalloc::{Allocator, Dlmalloc};

    const fn configured_heap() -> usize {
        let Some(value) = option_env!("NOTE_APP_HEAP_BYTES") else { return 262_144 };
        let mut result = 0;
        let mut index = 0;
        while index < value.len() {
            let byte = value.as_bytes()[index];
            assert!(byte >= b'0' && byte <= b'9');
            result = result * 10 + (byte - b'0') as usize;
            index += 1;
        }
        result
    }

    const PAGE: usize = 4096;
    const BUDGET: usize = configured_heap();

    #[repr(align(4096))]
    struct Storage([u8; BUDGET]);

    static mut STORAGE: Storage = Storage([0; BUDGET]);
    static LIMIT: AtomicUsize = AtomicUsize::new(0);
    static LENT: AtomicUsize = AtomicUsize::new(0);
    static mut HEAP: Dlmalloc<Arena> = Dlmalloc::new_with_allocator(Arena);

    struct Arena;

    // The backing store is aligned and lent once for the lifetime of the Wasm instance.
    unsafe impl Allocator for Arena {
        fn alloc(&self, size: usize) -> (*mut u8, usize, u32) {
            let available = (LIMIT.load(Ordering::Relaxed).min(BUDGET) / PAGE) * PAGE;
            if size > available || LENT.swap(available, Ordering::Relaxed) != 0 {
                return (ptr::null_mut(), 0, 0);
            }
            let base = unsafe { ptr::addr_of_mut!(STORAGE.0).cast::<u8>() };
            (base, available, 1)
        }

        fn remap(&self, _: *mut u8, _: usize, _: usize, _: bool) -> *mut u8 { ptr::null_mut() }
        fn free_part(&self, _: *mut u8, _: usize, _: usize) -> bool { false }
        fn free(&self, _: *mut u8, _: usize) -> bool { false }
        fn can_release_part(&self, _: u32) -> bool { false }
        fn allocates_zeros(&self) -> bool { true }
        fn page_size(&self) -> usize { PAGE }
    }

    pub fn allocate(layout: Layout, session: &Session<'_>) -> Option<NonNull<u8>> {
        LIMIT.store(session.call.heap_limit as usize, Ordering::Relaxed);
        // The one worker owning the instance dispatches callbacks serially.
        let heap = unsafe { &mut *ptr::addr_of_mut!(HEAP) };
        NonNull::new(unsafe { heap.malloc(layout.size(), layout.align()) })
    }

    pub unsafe fn deallocate(pointer: NonNull<u8>, layout: Layout, _: &Session<'_>) {
        let heap = unsafe { &mut *ptr::addr_of_mut!(HEAP) };
        unsafe { heap.free(pointer.as_ptr(), layout.size(), layout.align()) }
    }
}

#[cfg(not(any(target_arch = "xtensa", target_arch = "wasm32")))]
mod backend {
    use super::*;

    pub fn allocate(_: Layout, _: &Session<'_>) -> Option<NonNull<u8>> { None }
    pub unsafe fn deallocate(_: NonNull<u8>, _: Layout, _: &Session<'_>) {}
}
