use std::fmt;

use voile_core::language::Language;

use super::{language, shown};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct List<T>(pub(crate) Vec<T>);

impl<T: fmt::Display> fmt::Display for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let separator = match language() {
            Language::TraditionalChinese => "、",
        };
        let separator = shown(separator.to_owned());
        for (index, item) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(&separator)?;
            }
            write!(f, "{item}")?;
        }
        Ok(())
    }
}
