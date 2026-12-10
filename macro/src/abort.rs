//! Errors the macro reports at a span, without `proc-macro-error2`, whose
//! `pub use proc_macro` re-export a future Rust refuses (E0365). As that
//! crate did, an error unwinds out of the expansion and becomes a
//! `compile_error!` at the macro's entry point.

use std::{
    panic::{self, AssertUnwindSafe},
    sync::Arc,
};

use proc_macro2::TokenStream;

/// What [`abort!`] unwinds with: the error the expansion turns into.
pub(crate) struct Abort(pub(crate) syn::Error);

/// End the expansion with an error: at `$node`'s span with a formatted
/// message, optionally with a help note (folded into the message, as a
/// proc macro on stable Rust can emit no note of its own), or a `syn::Error`
/// as it is.
macro_rules! abort {
    ($error:expr) => {
        ::std::panic::panic_any($crate::abort::Abort(::syn::Error::from($error)))
    };
    ($node:expr, $message:expr; help = $help:expr) => {
        ::std::panic::panic_any($crate::abort::Abort(::syn::Error::new_spanned(
            &$node,
            format!("{}\n\n  = help: {}", $message, $help),
        )))
    };
    ($node:expr, $($message:tt)+) => {
        ::std::panic::panic_any($crate::abort::Abort(::syn::Error::new_spanned(&$node, format!($($message)+))))
    };
}
pub(crate) use abort;

/// The tokens `expand` produces, or the compile error an [`abort!`] in it
/// carries. Any other panic goes on as it was.
pub(crate) fn catch(expand: impl FnOnce() -> TokenStream) -> TokenStream {
    // An abort is no crash: it is not printed, every other panic is, as before.
    let previous = Arc::new(panic::take_hook());
    let others = Arc::clone(&previous);
    panic::set_hook(Box::new(move |info| {
        if !info.payload().is::<Abort>() {
            others(info);
        }
    }));
    let result = panic::catch_unwind(AssertUnwindSafe(expand));
    drop(panic::take_hook());
    if let Ok(previous) = Arc::try_unwrap(previous) {
        panic::set_hook(previous);
    }
    match result {
        Ok(tokens) => tokens,
        Err(payload) => match payload.downcast::<Abort>() {
            Ok(abort) => abort.0.to_compile_error(),
            Err(other) => panic::resume_unwind(other),
        },
    }
}
