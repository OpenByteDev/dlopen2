use super::{
    super::err::Error,
    from_raw::{FromRawResult, RawResult},
};

use std::ops::Deref;

/// Safe wrapper around cont reference.
///
/// This type is intended to be used only inside structures implementing `SymBorApi` trait.
/// In other cases you can as well use normal Rust reference.
#[derive(Debug, Clone, Copy)]
pub struct Ref<'lib, T: 'lib> {
    reference: &'lib T,
}

impl<'lib, T> Ref<'lib, T> {
    pub fn new(reference: &'lib T) -> Ref<'lib, T> {
        Ref { reference }
    }
}

impl<'lib, T> FromRawResult for Ref<'lib, T> {
    unsafe fn from_raw_result(raw_result: RawResult) -> Result<Self, Error> {
        unsafe {
            match raw_result {
                Ok(ptr) => {
                    if ptr.is_null() {
                        Err(Error::NullSymbol)
                    } else {
                        Ok(Ref {
                            reference: &*(*ptr as *const T),
                        })
                    }
                }
                Err(err) => Err(err),
            }
        }
    }
}

impl<'lib, T> Deref for Ref<'lib, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.reference
    }
}

// `Ref<'lib, T>` holds a shared reference `&'lib T` and exposes it via `Deref`,
// so sending it across threads requires `T: Sync` (matching `&T: Send`).
unsafe impl<'lib, T: Sync> Send for Ref<'lib, T> {}
unsafe impl<'lib, T: Sync> Sync for Ref<'lib, T> {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn ref_deref_and_copy() {
        let value = 42_i32;
        let r = Ref::new(&value);
        let r_copy = r;
        assert_eq!(*r, 42);
        assert_eq!(*r_copy, 42);
    }

    #[test]
    fn ref_send_and_sync_bounds() {
        fn assert_send<T: Send>() {}
        fn assert_sync<T: Sync>() {}

        // `i32` is `Sync`, so `Ref<'_, i32>` is both `Send` and `Sync`.
        assert_send::<Ref<'_, i32>>();
        assert_sync::<Ref<'_, i32>>();

        // Autoref-based negative trait check: `Cell<i32>` is `Send` but `!Sync`,
        // so `Ref<'_, Cell<i32>>` must NOT implement `Send`.
        trait IsSendFallback {
            fn is_send(&self) -> bool {
                false
            }
        }
        impl<T: ?Sized> IsSendFallback for &Probe<T> {}

        struct Probe<T: ?Sized>(std::marker::PhantomData<T>);
        impl<T: Send + ?Sized> Probe<T> {
            fn is_send(&self) -> bool {
                true
            }
        }

        let p_i32 = Probe::<Ref<'_, i32>>(std::marker::PhantomData);
        let p_cell = Probe::<Cell<i32>>(std::marker::PhantomData);
        let p_ref_cell = Probe::<Ref<'_, Cell<i32>>>(std::marker::PhantomData);
        let p_ref_rc = Probe::<Ref<'_, Rc<i32>>>(std::marker::PhantomData);

        assert!((&p_i32).is_send());
        assert!((&p_cell).is_send());
        assert!(!(&p_ref_cell).is_send());
        assert!(!(&p_ref_rc).is_send());
    }
}
