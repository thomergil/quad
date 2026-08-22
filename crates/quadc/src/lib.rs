//! The compiler, as one function from source text to geometry nothing else may skip.

mod compile;
mod suggest;

pub use compile::{compile, compile_with, face_for, Error};
pub use suggest::{suggest, Suggestion};
