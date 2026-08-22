//! The quad grammar.
//!
//! This crate holds no geometry types, so a parse cannot compute a position.

mod ast;
mod format;
mod lexer;
mod parser;
mod span;

pub use ast::*;
pub use format::format;
pub use lexer::{is_keyword, Arrow, Comment, KEYWORDS};
pub use parser::{parse, SyntaxError};
pub use span::Span;
