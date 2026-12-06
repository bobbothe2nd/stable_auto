//! Simulating `auto trait`s on stable Rust through blanket `impl`s

#![allow(clippy::incompatible_msrv)]
#![forbid(missing_docs)]
#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub use stable_auto_macros::{auto_leaf, auto_opaque, auto_trait, Auto};

mod private {
    pub trait SealedTuple {}
    impl<A: ?Sized> SealedTuple for super::AllImpl<A> {}
    impl<A: ?Sized> SealedTuple for super::Leaf<A> {}
    impl SealedTuple for () {}
    impl<A, B> SealedTuple for super::Combined<A, B> {}
}

/// Marker type to note that a type is a union, not a struct or enum.
pub enum Union {}

/// Marker type for enums with a `#[repr(T)]` attribute where `T` is a primitive integer.
#[repr(transparent)]
pub struct Repr<T>(T);

/// Marker type to note that a type is a union, not a struct or enum.
///
/// Also useful for validating padding because this is a packed `struct`.
#[repr(packed(1))]
pub struct Combined<A, B>(A, B);

/// Represents a leaf node in auto trait solving
///
/// Use this when you want to use an auto type to be used with multiple other types.
#[repr(transparent)]
pub struct Leaf<T: ?Sized = ()>(T);

/// Represents an opaque wrapper in auto trait solving
///
/// While mostly an implementation detail, this is used when a type is a always an auto leaf node.
#[repr(transparent)]
pub struct AllImpl<T: ?Sized = ()>(T);

/// A trait to automatically implement other traits if all fields implement them.
///
/// # Macro
///
/// Prefer to use `#[derive(Auto)]` instead of implementing manually.
/// Manual implementation is meant as an advanced (and unsafe) escape hatch if you want it to
/// represent something other than it's fields or `Self`.
///
/// This means, if `Send2` is a `#[auto_trait]`, these would be equal:
///
/// ```rust
/// # use std::cell::UnsafeCell;
/// unsafe trait Send2 {}
///
/// struct Foo {
///     a: UnsafeCell<u32>,
/// }
///
/// unsafe impl Send2 for Foo {}
/// ```
///
/// and:
///
/// ```rust
/// # use stable_auto::*; use std::cell::UnsafeCell;
/// #[auto_trait]
/// unsafe trait Send2 {}
///
/// struct Foo {
///     a: UnsafeCell<u32>,
/// }
///
/// unsafe impl Auto for Foo {
///     type Fields = stable_auto::AllImpl<u32>;
/// }
/// ```
///
/// # Safety
///
/// An `Auto` implementation must choose `Fields` such that every safety-relevant property that is supposed to propagate through the auto trait is correctly represented by `Fields`.
///
/// `type Fields = AllImpl<Self>` is always safe.
pub unsafe trait Auto {
    /// Must represent all the unique types contained within this type; else unsound
    type Fields: private::SealedTuple + ?Sized;
}

unsafe impl<T: ?Sized> Auto for AllImpl<T> {
    type Fields = Self;
}
unsafe impl<T: ?Sized> Auto for Leaf<T> {
    type Fields = Self;
}
unsafe impl<A, B> Auto for Combined<A, B> {
    type Fields = Self;
}
unsafe impl Auto for Union {
    type Fields = AllImpl<Self>;
}
unsafe impl<T> Auto for Repr<T> {
    type Fields = AllImpl<Self>;
}
unsafe impl<T: ?Sized> Auto for &T {
    type Fields = AllImpl<Self>;
}
unsafe impl<T: ?Sized> Auto for &mut T {
    type Fields = AllImpl<Self>;
}
unsafe impl<T: ?Sized> Auto for *const T {
    type Fields = AllImpl<Self>;
}
unsafe impl<T: ?Sized> Auto for *mut T {
    type Fields = AllImpl<Self>;
}
unsafe impl Auto for () {
    type Fields = Self;
}
unsafe impl<T, const N: usize> Auto for [T; N] {
    type Fields = AllImpl<Self>;
}

macro_rules! impl_auto_leaf {
    ($(<$($generics:ident),*> $(extern $extern:literal)? fn($($args:ident),*$(,)?)$(->$ret:ident)?)*) => {$(
        unsafe impl <$($generics),*> $crate::Auto for $(extern $extern)? fn($($args),*)$(->$ret)? {
            type Fields = $crate::AllImpl<Self>;
        }
        unsafe impl <$($generics),*> $crate::Auto for unsafe $(extern $extern)? fn($($args),*)$(->$ret)? {
            type Fields = $crate::AllImpl<Self>;
        }
    )*};
    (<P: Pattern> $($ty:ident$(<$lifetime:lifetime>)?)*) => {$(
        impl_auto_leaf!($ty<$($lifetime)?, &str>);
        impl_auto_leaf!($ty<$($lifetime)?, char>);
        impl_auto_leaf!($ty<$($lifetime)?, &[char]>);
        unsafe impl<P: FnMut(char) -> bool> Auto for $ty<$($lifetime)?, P> {
            type Fields = AllImpl<Self>;
        }
    )*};
    ($(<$($generics:ident$(: ?$Sized:ident)?),*> $ty:ty)*) => {$(
        unsafe impl <$($generics: $(?$Sized)?),*> $crate::Auto for $ty {
            type Fields = $crate::AllImpl<Self>;
        }
    )*};
    ($($ty:ty)*) => {$(
        unsafe impl $crate::Auto for $ty {
            type Fields = $crate::AllImpl<Self>;
        }
    )*};
}

#[rustfmt::skip]
mod funcs;
#[rustfmt::skip]
mod tuples;

#[rustfmt::skip]
mod leaf;
#[rustfmt::skip]
mod leaf_arch;

#[cfg(feature = "alloc")]
#[rustfmt::skip]
mod leaf_alloc;

#[cfg(feature = "std")]
#[rustfmt::skip]
mod leaf_std;
#[cfg(feature = "std")]
#[rustfmt::skip]
mod leaf_os;
