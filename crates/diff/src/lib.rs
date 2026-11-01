//! The diff engine of NurGit, copied from NurDiff (`nurdiff-core`, commit ef3d490): line-by-line comparison
//! (Myers, with anchors for the histogram and patience strategies), changed parts inside a line,
//! side-by-side rows, hunks and the unified view. No dependency on the UI or on Git.
//!
//! Copied, not shared: the two projects may diverge. If the engine is changed in both, extract a shared crate.
//! Left out on purpose: directory comparison, merge, report, the `~/.nurdiff` configuration and the
//! classification of minor differences, which a Git client does not need (yet).
//!
//! - `text`: decoding bytes as text (encoding, line ending), splitting into lines
//! - `diff`: line-by-line comparison and side-by-side rows, hunks
//! - `inline`: changed parts inside a line
//! - `unified`: the rows of a comparison in a single list
//! - `coded`: errors as a stable code plus parameters

pub(crate) mod anchors;
pub(crate) mod coded;
pub(crate) mod diff;
pub(crate) mod inline;
pub(crate) mod text;
pub(crate) mod unified;

pub use coded::{Coded, CodedError};
pub use diff::{
    compute_hunks, diff_lines, diff_lines_aligned, edits_with_algorithm, max_line_width, Algorithm,
    Cell, DiffOptions, DiffStats, Edit, Hunk, HunkKind, Row, RowKind, Whitespace,
};
pub use inline::{inline_marks, Mark};
pub use text::{
    decode, encode, read_text_file, split_lines, EncodeError, Encoding, Eol, TextError, TextFile,
    MAX_TEXT_BYTES,
};
pub use unified::{
    layout as unified_layout, slice as unified_slice, UnifiedKind, UnifiedRow, UnifiedSpan,
};
