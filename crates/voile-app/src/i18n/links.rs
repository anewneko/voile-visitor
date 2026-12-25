use super::{List, Phrase, counted, messages};

messages! {
    pub(crate) enum Backlinks {
        Title => { zh: "反向連結", en: "Backlinks", ja: "バックリンク" },
        TitleCounted { count: usize } => {
            zh: "反向連結（{count}）",
            en: "Backlinks ({count})",
            ja: "バックリンク（{count}）",
        },
        Checking => { zh: "查詢中…", en: "Checking…", ja: "確認中…" },
        Nothing => {
            zh: "沒有其他文件連到這裡。",
            en: "No other documents link here.",
            ja: "他のドキュメントからのリンクはありません。",
        },
        Failed { error: Phrase } => {
            zh: "無法查詢反向連結：{error}",
            en: "Couldn't check backlinks: {error}",
            ja: "バックリンクを確認できませんでした：{error}",
        },
        Row { place: String, count: usize } => {
            zh: "{place}　{count} 個連結",
            en: "{place} · {links}" with (links = counted(count, "link", "links")),
            ja: "{place}　リンク {count} 件",
        },
    }

    pub(crate) enum Broken {
        Count { count: usize } => {
            zh: "斷鏈（{count}）",
            en: "Broken links ({count})",
            ja: "リンク切れ（{count}）",
        },
        CountUnknown => { zh: "斷鏈（？）", en: "Broken links (?)", ja: "リンク切れ（？）" },
        CountPending => { zh: "斷鏈（…）", en: "Broken links (…)", ja: "リンク切れ（…）" },
        Updating => { zh: "更新中…", en: "Updating…", ja: "更新中…" },
        Nothing => {
            zh: "沒有斷掉的連結。",
            en: "There are no broken links.",
            ja: "リンク切れはありません。",
        },
        Failed { error: Phrase } => {
            zh: "無法檢查斷鏈：{error}",
            en: "Couldn't check for broken links: {error}",
            ja: "リンク切れを確認できませんでした：{error}",
        },
        FileMissing => { zh: "找不到檔案", en: "File not found", ja: "ファイルが見つかりません" },
        HeadingMissing => {
            zh: "找不到標題",
            en: "Heading not found",
            ja: "見出しが見つかりません",
        },
        Repair => { zh: "修復…", en: "Repair…", ja: "修復…" },
    }

    pub(crate) enum Moving {
        Picker => {
            zh: "改名／移動到…（只能在同一個書庫內）",
            en: "Rename or move to… (within the same library only)",
            ja: "名前の変更／移動先…（同じライブラリ内のみ）",
        },
        NoDocument => {
            zh: "沒有開啟的文件可以改名或移動",
            en: "There is no open document to rename or move",
            ja: "名前の変更／移動ができるドキュメントが開かれていません",
        },
        NotLoaded => {
            zh: "這一頁沒有載入文件，無法改名或移動",
            en: "No document is loaded on this page, so it can't be renamed or moved",
            ja: "このページにはドキュメントが読み込まれていないため、名前の変更／移動はできません",
        },
        PromptOpen => {
            zh: "請先處理分頁上的詢問卡片，再改名或移動",
            en: "Respond to the prompt in the tab before renaming or moving",
            ja: "タブの確認メッセージに答えてから名前の変更／移動をしてください",
        },
        NotInLibrary => {
            zh: "只有書庫內的文件可以改名或移動（在「⋯」選單的「書庫」新增書庫）",
            en: "Only documents in a library can be renamed or moved. Add a library from \
                 \"Library\" in the \"⋯\" menu.",
            ja: "名前の変更／移動ができるのは、ライブラリ内のドキュメントだけです。ライブラリは「⋯」\
                 メニューの「ライブラリ」から追加してください。",
        },
        Failed { error: Phrase } => {
            zh: "無法改名／移動：{error}",
            en: "Couldn't rename or move: {error}",
            ja: "名前の変更／移動ができませんでした：{error}",
        },
        Followed { path: String } => {
            zh: "文件已被移到 {path}，分頁已跟到新位置",
            en: "The document was moved to {path}, and the tab now shows the new location",
            ja: "ドキュメントが {path} に移動されたため、タブも新しい場所に切り替えました",
        },
        DocumentMoved { name: String, documents: usize, links: usize } => {
            zh: "已移到 {name}，更新了 {documents} 份文件中的 {links} 個連結",
            en: "Moved to {name} and updated {changed} in {places}" with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{name} に移動し、{documents} 件のドキュメントにある {links} 件のリンクを更新しました",
        },
        FolderRenamed { name: String, documents: usize, links: usize } => {
            zh: "資料夾已改名為 {name}，更新了 {documents} 份文件中的 {links} 個連結",
            en: "Renamed the folder to {name} and updated {changed} in {places}" with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "フォルダーの名前を {name} に変更し、{documents} 件のドキュメントにある {links} 件の\
                 リンクを更新しました",
        },
        Skipped { count: usize, names: List<String> } => {
            zh: "{count} 份文件在移動途中被其他程式修改，沒有更新：{names}",
            en: if one(count) "1 document was modified by another app during the move and \
                 wasn't updated: {names}"
                else "{count} documents were modified by another app during the move and \
                 weren't updated: {names}",
            ja: "移動中に別のアプリで変更された {count} 件のドキュメントは更新していません：{names}",
        },
    }
}

#[cfg(test)]
mod tests {
    use voile_core::language::{Language, LanguageChoice};

    use super::{List, Moving, Phrase};
    use crate::i18n::common::Common;
    use crate::i18n::{Clauses, apply};

    fn summary(documents: usize, links: usize, count: usize) -> String {
        let name = "c.md".to_owned();
        let names = List(vec!["b.md".to_owned(); count]);
        let error = Phrase::from(Moving::NotLoaded);
        Clauses(vec![
            Moving::DocumentMoved {
                name,
                documents,
                links,
            }
            .into(),
            Moving::Skipped { count, names }.into(),
            Common::IndexLater { error }.into(),
        ])
        .to_string()
    }

    #[test]
    fn the_parts_of_a_move_read_as_one_sentence() {
        apply(LanguageChoice::Fixed(Language::English));
        assert!(summary(1, 3, 1).starts_with(
            "Moved to c.md and updated 3 links in 1 document; 1 document was modified by another \
             app during the move and wasn't updated: b.md; the library index will be updated \
             later: "
        ));
        assert!(summary(2, 1, 2).starts_with(
            "Moved to c.md and updated 1 link in 2 documents; 2 documents were modified by \
             another app during the move and weren't updated: b.md, b.md; "
        ));
        apply(LanguageChoice::Fixed(Language::Japanese));
        assert!(summary(1, 3, 1).starts_with(
            "c.md に移動し、1 件のドキュメントにある 3 件のリンクを更新しました；移動中に別のアプリで\
             変更された 1 件のドキュメントは更新していません：b.md；"
        ));
    }
}
