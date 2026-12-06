use colored::Colorize;
use std::io;
use ty::{ExitStatus, run};

#[cfg(all(
    not(target_os = "macos"),
    not(target_os = "windows"),
    not(target_os = "openbsd"),
    not(target_os = "aix"),
    not(target_os = "android"),
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "powerpc64",
        target_arch = "riscv64"
    )
))]
mod allocator {
    use std::alloc::{GlobalAlloc, Layout};

    use tikv_jemallocator::Jemalloc;

    #[global_allocator]
    static GLOBAL: Allocator = Allocator;

    struct Allocator;

    // SAFETY: All blocks are allocated and freed by Jemalloc using their original layouts.
    #[expect(unsafe_code)]
    unsafe impl GlobalAlloc for Allocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: The caller supplies a valid allocation layout.
            unsafe { Jemalloc.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            // SAFETY: The caller supplies a valid allocation layout.
            unsafe { Jemalloc.alloc_zeroed(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: ptr is a live Jemalloc allocation with this layout.
            unsafe { Jemalloc.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            // Small buffers that change size class must move. Allocating a replacement
            // through the thread cache avoids looking up arena metadata for the old
            // block. Limit the copy to small buffers, since nearby sizes can share a
            // class and larger allocations may grow or shrink in place.
            const MAX_COPY_SIZE: usize = 2048;
            let copy_len = layout.size().min(new_size);
            if copy_len > MAX_COPY_SIZE {
                // SAFETY: The caller supplies a valid Jemalloc allocation and new size.
                return unsafe { Jemalloc.realloc(ptr, layout, new_size) };
            }

            // SAFETY: GlobalAlloc::realloc requires new_size to be nonzero and
            // representable when rounded up to the original alignment.
            let new_layout = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
            // SAFETY: new_layout is valid and has nonzero size.
            let replacement = unsafe { Jemalloc.alloc(new_layout) };
            if replacement.is_null() {
                // Jemalloc may still be able to resize the existing allocation in place.
                // SAFETY: ptr remains live with the original layout.
                return unsafe { Jemalloc.realloc(ptr, layout, new_size) };
            }

            // SAFETY: Both allocations are live and disjoint. The prefix fits in both.
            unsafe {
                ptr.copy_to_nonoverlapping(replacement, copy_len);
                Jemalloc.dealloc(ptr, layout);
            }
            replacement
        }
    }
}

fn main() -> ExitStatus {
    run().unwrap_or_else(|error| {
        use io::Write;

        // Exit "gracefully" on broken pipe errors.
        //
        // See: https://github.com/BurntSushi/ripgrep/blob/bf63fe8f258afc09bae6caa48f0ae35eaf115005/crates/core/main.rs#L47C1-L61C14
        if error.chain().any(|cause| {
            cause
                .downcast_ref::<io::Error>()
                .is_some_and(|ioerr| ioerr.kind() == io::ErrorKind::BrokenPipe)
        }) {
            return ExitStatus::Success;
        }

        // Use `writeln` instead of `eprintln` to avoid panicking when the stderr pipe is broken.
        let mut stderr = io::stderr().lock();

        // This communicates that this isn't a linter error but ty itself hard-errored for
        // some reason (e.g. failed to resolve the configuration)
        writeln!(stderr, "{}", "ty failed".red().bold()).ok();
        // Currently we generally only see one error, but e.g. with io errors when resolving
        // the configuration it is help to chain errors ("resolving configuration failed" ->
        // "failed to read file: subdir/pyproject.toml")
        for cause in error.chain() {
            writeln!(stderr, "  {} {cause}", "Cause:".bold()).ok();
        }

        ExitStatus::Error
    })
}
