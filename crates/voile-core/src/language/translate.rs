use std::path::{Display, Path, PathBuf};

use super::{Language, Localized};
use crate::document::BlockId;
use crate::library::LibraryEntry;

/// 訊息裡帶入的值以介面語言顯示的樣子；錯誤與原因會換語言，其他的值維持原樣。
pub(crate) trait Shown {
    type Shown<'a>
    where
        Self: 'a;

    fn shown(&self, language: Language) -> Self::Shown<'_>;
}

impl<T: Localized> Shown for T {
    type Shown<'a>
        = String
    where
        T: 'a;

    fn shown(&self, language: Language) -> String {
        self.localized(language)
    }
}

impl Shown for PathBuf {
    type Shown<'a> = Display<'a>;

    fn shown(&self, _language: Language) -> Display<'_> {
        Path::display(self)
    }
}

/// 解析器的說明是英文，維持原文；自訂的檢查固定是中文，換成解析器用的寫法。
impl Shown for serde_json::Error {
    type Shown<'a> = String;

    fn shown(&self, language: Language) -> String {
        let text = self.to_string();
        if language == Language::TraditionalChinese || text.is_ascii() {
            text
        } else {
            "invalid data".to_owned()
        }
    }
}

macro_rules! shown_as_is {
    ($($kind:ty),+ $(,)?) => { $(
        impl Shown for $kind {
            type Shown<'a> = &'a Self where Self: 'a;

            fn shown(&self, _language: Language) -> &Self {
                self
            }
        }
    )+ };
}

shown_as_is!(
    u8,
    u32,
    usize,
    char,
    &str,
    String,
    BlockId,
    LibraryEntry,
    Vec<PathBuf>,
    notify::Error,
    rusqlite::Error,
);

/// 為錯誤與原因宣告英文與日文，並實作 [`Localized`]；中文是原本的 `Display`。
///
/// ```ignore
/// localized! {
///     ExampleError {
///         Empty => { en: "Enter a name", ja: "名前を入力してください" },
///         Read { path, source } => {
///             en: "Couldn't read {path}: {source}",
///             ja: "{path} を読み取れませんでした：{source}",
///         },
///     }
/// }
/// ```
///
/// 欄位先轉成 [`Shown`] 的樣子才帶入，所以裡面的錯誤也會換語言。要用欄位算出別的值時加上
/// `with (名稱 = 運算式)`。
macro_rules! localized {
    ($(
        $kind:ty {
            $($item:ident $({ $($field:ident),+ })? $(( $value:ident ))? => {
                en: $en:literal $(with ($($en_part:ident = $en_value:expr),+))?,
                ja: $ja:literal $(with ($($ja_part:ident = $ja_value:expr),+))? $(,)?
            }),+ $(,)?
        }
    )+) => { $(
        impl $crate::language::Localized for $kind {
            fn localized(&self, language: $crate::language::Language) -> String {
                match language {
                    $crate::language::Language::TraditionalChinese => self.to_string(),
                    $crate::language::Language::English => match self {
                        $(Self::$item $({ $($field,)+ .. })? $(($value))? => {
                            $($(let $field = $crate::language::Shown::shown($field, language);)+)?
                            $(let $value = $crate::language::Shown::shown($value, language);)?
                            $($(let $en_part = $en_value;)+)?
                            format!($en)
                        }),+
                    },
                    $crate::language::Language::Japanese => match self {
                        $(Self::$item $({ $($field,)+ .. })? $(($value))? => {
                            $($(let $field = $crate::language::Shown::shown($field, language);)+)?
                            $(let $value = $crate::language::Shown::shown($value, language);)?
                            $($(let $ja_part = $ja_value;)+)?
                            format!($ja)
                        }),+
                    },
                }
            }
        }
    )+ };
}

pub(crate) use localized;
