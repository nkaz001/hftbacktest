use std::{
    alloc,
    borrow::{Borrow, BorrowMut},
    fmt,
    fmt::{Debug, Formatter, Pointer},
    mem::{align_of, forget, size_of},
    ops::{Deref, DerefMut, Index, IndexMut},
    ptr::{NonNull, slice_from_raw_parts_mut, without_provenance_mut},
    slice::SliceIndex,
};

pub const CACHE_LINE_SIZE: usize = 64;

pub struct AlignedArray<T, const ALIGNMENT: usize> {
    ptr: NonNull<[T]>,
    len: usize,
}

impl<T, const ALIGNMENT: usize> Drop for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn drop(&mut self) {
        let size = self.len * size_of::<T>();
        if size > 0 {
            unsafe {
                let layout = alloc::Layout::from_size_align_unchecked(size, ALIGNMENT);
                alloc::dealloc(self.ptr.as_ptr() as _, layout);
            }
        }
    }
}

impl<T, const ALIGNMENT: usize> AlignedArray<T, ALIGNMENT> {
    const VALID_ALIGNMENT: () = assert!(
        ALIGNMENT.is_power_of_two() && ALIGNMENT >= align_of::<T>(),
        "`ALIGNMENT` must be a power of two and at least `align_of::<T>()`"
    );

    /// Dictated by the requirements of
    /// [`alloc::Layout`](https://doc.rust-lang.org/alloc/alloc/struct.Layout.html).
    /// "`size`, when rounded up to the nearest multiple of `align`, must not overflow `isize`
    /// (i.e. the rounded value must be less than or equal to `isize::MAX`)".
    pub const MAX_CAPACITY: usize = isize::MAX as usize - (ALIGNMENT - 1);

    /// Creates a new aligned array with length `len`.
    ///
    /// ```compile_fail
    /// use hftbacktest::prelude::AlignedArray;
    /// let _ = AlignedArray::<u8, 3>::new(1);
    /// ```
    #[inline]
    pub fn new(len: usize) -> Self {
        let () = Self::VALID_ALIGNMENT;
        if len == 0 {
            panic!("`len` cannot be zero.");
        }
        let size = len
            .checked_mul(size_of::<T>())
            .expect("`len * size_of::<T>()` overflowed `usize`");
        assert!(
            size <= Self::MAX_CAPACITY,
            "`len * size_of::<T>()` cannot exceed isize::MAX - (ALIGNMENT - 1)"
        );
        let ptr = if size == 0 {
            let raw = without_provenance_mut::<T>(ALIGNMENT);
            unsafe { NonNull::new_unchecked(slice_from_raw_parts_mut(raw, len)) }
        } else {
            let layout = alloc::Layout::from_size_align(size, ALIGNMENT)
                .expect("Invalid alignment or size for `Layout`");
            unsafe {
                let ptr = alloc::alloc(layout);
                if ptr.is_null() {
                    alloc::handle_alloc_error(layout);
                }
                NonNull::new_unchecked(slice_from_raw_parts_mut(ptr as *mut T, len))
            }
        };
        Self { ptr, len }
    }

    #[inline]
    pub fn as_mut_ptr(&mut self) -> *mut [T] {
        self.ptr.as_ptr()
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { self.ptr.as_mut() }
    }

    #[inline]
    pub fn as_ptr(&self) -> *const [T] {
        self.ptr.as_ptr()
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        unsafe { self.ptr.as_ref() }
    }

    #[allow(clippy::len_without_is_empty)]
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Consumes the ``AlignedArray``, returning a wrapped fat pointer, similar to ``Box::into_raw``.
    pub fn into_raw(mut self) -> *mut [T] {
        let ptr = self.as_mut_ptr();
        forget(self);
        ptr
    }

    /// Constructs an AlignedArray from a fat pointer, similar to ``Box::from_raw``, but with
    /// the specified alignment.
    ///
    /// # Safety
    /// This function is unsafe because improper use may lead to memory problems. For example, a
    /// double-free may occur if the function is called twice on the same fat pointer.
    ///
    /// The fat pointer must originate from [`AlignedArray::into_raw`].
    pub unsafe fn from_raw(ptr: *mut [T]) -> Self {
        Self {
            ptr: unsafe { NonNull::new_unchecked(ptr) },
            len: ptr.len(),
        }
    }
}

impl<T, const ALIGNMENT: usize> AsMut<[T]> for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn as_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T, const ALIGNMENT: usize> AsRef<[T]> for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T, const ALIGNMENT: usize> Borrow<[T]> for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn borrow(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T, const ALIGNMENT: usize> BorrowMut<[T]> for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn borrow_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T, const ALIGNMENT: usize> Debug for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl<T, const ALIGNMENT: usize> Deref for AlignedArray<T, ALIGNMENT> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<T, const ALIGNMENT: usize> DerefMut for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.as_mut_slice()
    }
}

impl<T, const ALIGNMENT: usize, Idx: SliceIndex<[T]>> Index<Idx> for AlignedArray<T, ALIGNMENT> {
    type Output = <Idx as SliceIndex<[T]>>::Output;

    #[inline]
    fn index(&self, index: Idx) -> &Self::Output {
        &self.as_slice()[index]
    }
}

impl<T, const ALIGNMENT: usize, Idx: SliceIndex<[T]>> IndexMut<Idx> for AlignedArray<T, ALIGNMENT> {
    #[inline]
    fn index_mut(&mut self, index: Idx) -> &mut Self::Output {
        &mut self.as_mut_slice()[index]
    }
}

#[cfg(test)]
mod tests {
    use super::{AlignedArray, CACHE_LINE_SIZE};

    #[test]
    fn test_aligned_array_zst() {
        let mut arr = AlignedArray::<(), CACHE_LINE_SIZE>::new(4);
        assert_eq!(arr.len(), 4);
        assert_eq!(arr.as_slice().len(), 4);
        assert_eq!(arr.as_mut_slice().len(), 4);
        assert_eq!((arr.as_ptr() as *const () as usize) % CACHE_LINE_SIZE, 0);
        let raw = arr.into_raw();
        let rebuilt = unsafe { AlignedArray::<(), CACHE_LINE_SIZE>::from_raw(raw) };
        assert_eq!(rebuilt.len(), 4);
    }

    #[test]
    #[should_panic(expected = "overflowed")]
    fn test_aligned_array_overflow_panics() {
        let _ = AlignedArray::<u64, CACHE_LINE_SIZE>::new(usize::MAX / 8 + 2);
    }
}
