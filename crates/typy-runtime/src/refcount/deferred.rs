//! The objects whose release waits until the release that reached them returns, so freeing a
//! long chain never nests deeper than `DEPTH` releases (MEM-01), as CPython's trashcan bounds
//! its own.

use core::ptr::null_mut;

use crate::cell::ProgramCell;
use crate::header::ObjectHeader;

/// How many releases may nest before an object whose last reference goes waits instead: few
/// enough that the nested frames fit in the stack the recursion check leaves free.
pub(super) const DEPTH: usize = 32;

/// The release in progress: how deep it nests, and the objects that wait, last in first out.
struct Deferred {
    depth: usize,
    objects: *mut *mut ObjectHeader,
    length: usize,
    capacity: usize,
}

static DEFERRED: ProgramCell<Deferred> = ProgramCell::new(Deferred {
    depth: 0,
    objects: null_mut(),
    length: 0,
    capacity: 0,
});

/// Where a release of an object whose last reference went stands.
pub(super) enum Turn {
    /// No other release is in progress: this one frees what waits when it is done.
    Outermost,
    /// Inside another release, within `DEPTH`.
    Nested,
    /// Too deep: the object waits for the outermost release.
    Waits,
}

/// Enters the release of `object`, or keeps `object` to free later when releases nest `DEPTH`
/// deep already.
pub(super) fn enter(object: *mut ObjectHeader) -> Turn {
    DEFERRED.with(|deferred| {
        if deferred.depth >= DEPTH {
            deferred.push(object);
            return Turn::Waits;
        }
        deferred.depth += 1;
        if deferred.depth == 1 {
            Turn::Outermost
        } else {
            Turn::Nested
        }
    })
}

/// Leaves a release that `enter` entered.
pub(super) fn leave() {
    DEFERRED.with(|deferred| deferred.depth -= 1);
}

/// Takes the object that waited last, or null when none waits.
pub(super) fn next() -> *mut ObjectHeader {
    DEFERRED.with(Deferred::pop)
}

impl Deferred {
    fn push(&mut self, object: *mut ObjectHeader) {
        if self.length == self.capacity {
            let capacity = (self.capacity * 2).max(16);
            let size = crate::allocator::array_size(capacity, size_of::<*mut ObjectHeader>(), 0);
            self.objects = crate::allocator::reallocate(self.objects.cast(), size).cast();
            self.capacity = capacity;
        }
        // SAFETY: the array holds `capacity` pointers and `length` is below it.
        unsafe { self.objects.add(self.length).write(object) };
        self.length += 1;
    }

    fn pop(&mut self) -> *mut ObjectHeader {
        if self.length == 0 {
            return null_mut();
        }
        self.length -= 1;
        // SAFETY: the first `length + 1` pointers of the array were written by `push`.
        unsafe { self.objects.add(self.length).read() }
    }
}

#[cfg(test)]
mod tests;
