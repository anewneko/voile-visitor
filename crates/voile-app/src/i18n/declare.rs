/// 宣告介面訊息，每一則都要有三種語言：
///
/// ```ignore
/// messages! {
///     pub(crate) enum Example {
///         Save => { zh: "儲存", en: "Save", ja: "保存" },
///         Found { count: usize } => {
///             zh: "找到 {count} 份文件",
///             en: "Found {documents}" with (documents = counted(count, "document", "documents")),
///             ja: "ドキュメントが {count} 件見つかりました",
///         },
///         Deleted { count: usize } => {
///             zh: "已刪除 {count} 個檔案",
///             en: if one(count) "1 file was deleted" else "{count} files were deleted",
///             ja: "{count} 件のファイルを削除しました",
///         },
///     }
/// }
/// ```
///
/// 英文的名詞跟著數量變時用 `with` 產生整個片語（[`super::counted`]），動詞也跟著變時用
/// `if one(數量)` 分成兩句。
macro_rules! messages {
    ($(
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($item:ident $({ $($field:ident : $kind:ty),+ $(,)? })? => {
                zh: $zh:literal,
                en: $(if one($count:ident) $single:literal else)? $en:literal
                    $(with ($($part:ident = $value:expr),+ $(,)?))?,
                ja: $ja:literal $(,)?
            }),+ $(,)?
        }
    )+) => { $(
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $vis enum $name { $($item $({ $($field: $kind),+ })?),+ }

        impl $name {
            fn text(&self, language: ::voile_core::language::Language) -> String {
                match language {
                    ::voile_core::language::Language::TraditionalChinese => self.chinese(),
                    ::voile_core::language::Language::English => self.english(),
                    ::voile_core::language::Language::Japanese => self.japanese(),
                }
            }

            fn chinese(&self) -> String {
                match self { $(Self::$item $({ $($field),+ })? => format!($zh)),+ }
            }

            fn english(&self) -> String {
                match self { $(Self::$item $({ $($field),+ })? => {
                    $($(let $part = $value;)+)?
                    $(if $crate::i18n::plural::is_one($count) {
                        return format!($single);
                    })?
                    format!($en)
                }),+ }
            }

            fn japanese(&self) -> String {
                match self { $(Self::$item $({ $($field),+ })? => format!($ja)),+ }
            }
        }

        $crate::i18n::declare::shown_as_text!($name);
    )+ };
}

/// 還沒翻成英文與日文的訊息，所有語言都先顯示中文。
///
/// 用到的檔案列在 `pending.rs`。翻譯時改用 [`messages!`]，編譯器會列出缺少的語言。
#[expect(unused_macros, reason = "全部翻完了，核心的錯誤翻完時一起刪除")]
macro_rules! untranslated {
    ($(
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($item:ident $({ $($field:ident : $kind:ty),+ $(,)? })? => $zh:literal),+ $(,)?
        }
    )+) => { $(
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $vis enum $name { $($item $({ $($field: $kind),+ })?),+ }

        impl $name {
            fn text(&self, _language: ::voile_core::language::Language) -> String {
                match self { $(Self::$item $({ $($field),+ })? => format!($zh)),+ }
            }
        }

        $crate::i18n::declare::shown_as_text!($name);
    )+ };
}

macro_rules! shown_as_text {
    ($name:ident) => {
        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                let text = self.text($crate::i18n::language());
                f.write_str(&$crate::i18n::shown(text))
            }
        }

        impl From<$name> for $crate::i18n::Phrase {
            fn from(message: $name) -> Self {
                Self::message(message)
            }
        }

        impl<'a> ::iced::widget::text::IntoFragment<'a> for $name {
            fn into_fragment(self) -> ::iced::widget::text::Fragment<'a> {
                ::iced::widget::text::Fragment::Owned(self.to_string())
            }
        }

        #[cfg(test)]
        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                let shown = self.to_string();
                shown == *other
            }
        }
    };
}

pub(super) use {messages, shown_as_text};
