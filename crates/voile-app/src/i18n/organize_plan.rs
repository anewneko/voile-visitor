use super::{List, Phrase, counted, messages};

messages! {
    pub(crate) enum Confirm {
        Changes => {
            zh: "會改動這些檔案",
            en: "These files will change",
            ja: "変更されるファイル",
        },
        Change { path: String, what: Effect } => {
            zh: "・{path}：{what}",
            en: "• {path}: {what}",
            ja: "・{path}：{what}",
        },
        ChangeAndRelink { path: String, what: Effect, links: usize } => {
            zh: "・{path}：{what}，改 {links} 個連結",
            en: "• {path}: {what}, and update {changed}"
                with (changed = counted(links, "link", "links")),
            ja: "・{path}：{what}、{links} 件のリンクを更新",
        },
        Total { documents: usize, links: usize } => {
            zh: "總計更新 {documents} 份文件中的 {links} 個連結。",
            en: "In total, {changed} in {places} will be updated." with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "合計で {documents} 件のドキュメントにある {links} 件のリンクを更新します。",
        },
        Warnings => { zh: "請注意", en: "Note", ja: "注意" },
        Unreadable { path: String, reason: Phrase } => {
            zh: "・無法讀取、不會更新：{path}（{reason}）",
            en: "• Couldn't be read and won't be updated: {path} ({reason})",
            ja: "・読み取れないため更新されません：{path}（{reason}）",
        },
        NoUndo => {
            zh: "這個操作無法用 Ctrl+Z 復原；已開分頁的復原紀錄會因重新載入而清掉。",
            en: "This can't be undone with Ctrl+Z. Open tabs that show these files will be \
                 reloaded, which clears their undo history.",
            ja: "この操作は Ctrl+Z では元に戻せません。これらのファイルを開いているタブは再読み込みされ、\
                 元に戻す操作の履歴が消去されます。",
        },
        Move => { zh: "搬移", en: "Move", ja: "移動" },
        Split => { zh: "拆分", en: "Split", ja: "分割" },
        Merge => { zh: "合併", en: "Merge", ja: "結合" },
    }

    pub(crate) enum Effect {
        Created => { zh: "建立", en: "Create", ja: "作成" },
        Receives { blocks: usize } => {
            zh: "移入 {blocks} 個區塊",
            en: "Move {moved} in" with (moved = counted(blocks, "block", "blocks")),
            ja: "{blocks} 個のブロックをここに移動",
        },
        Gives { blocks: usize } => {
            zh: "移出 {blocks} 個區塊",
            en: "Move {moved} out" with (moved = counted(blocks, "block", "blocks")),
            ja: "{blocks} 個のブロックをここから移動",
        },
        Lists { sections: usize } => {
            zh: "{sections} 節換成連到新文件的清單",
            en: "Replace {replaced} with a list of links to the new documents"
                with (replaced = counted(sections, "section", "sections")),
            ja: "{sections} 個のセクションを新しいドキュメントへのリンクの一覧に置き換え",
        },
        Absorbs { documents: usize } => {
            zh: "併入 {documents} 份文件",
            en: "Merge in {merged}" with (merged = counted(documents, "document", "documents")),
            ja: "{documents} 件のドキュメントを取り込み",
        },
        Redirect => {
            zh: "內容換成轉址",
            en: "Replace the content with a redirect",
            ja: "内容をリダイレクトに置き換え",
        },
        Deleted => { zh: "移到資源回收筒", en: "Move to Recycle Bin", ja: "ごみ箱に移動" },
        Relinked { links: usize } => {
            zh: "改 {links} 個連結",
            en: "Update {changed}" with (changed = counted(links, "link", "links")),
            ja: "{links} 件のリンクを更新",
        },
    }

    pub(crate) enum Warning {
        Dangling { path: String, labels: List<String> } => {
            zh: "・被搬走的段落用到 {labels} 的定義，但定義留在 {path}（不會自動處理）",
            en: "• The moved blocks use definitions that will stay in {path}: {labels} (this \
                 won't be fixed automatically)",
            ja: "・移動するブロックは {labels} の定義を使っていますが、定義は {path} に残ります\
                 （自動では処理されません）",
        },
        DroppedFields { path: String, fields: List<String> } => {
            zh: "・{path} 的 frontmatter 欄位 {fields} 會被捨棄（標籤會併入第一份）",
            en: "• These front matter fields in {path} will be discarded: {fields} (tags are \
                 merged into the first document)",
            ja: "・{path} のフロントマターの項目 {fields} は破棄されます（タグは最初のドキュメントに\
                 まとめます）",
        },
        TagsNotMerged { reason: Phrase } => {
            zh: "・標籤無法併入第一份文件：{reason}",
            en: "• The tags can't be merged into the first document: {reason}",
            ja: "・タグを最初のドキュメントにまとめられません：{reason}",
        },
        LowestLevel { path: String } => {
            zh: "・{path} 有六級標題，下移後仍是六級",
            en: "• {path} has level 6 headings, which will stay at level 6",
            ja: "・{path} にはレベル 6 の見出しがあり、下げてもレベル 6 のままです",
        },
        UnknownAnchors { path: String, dests: List<String> } => {
            zh: "・{path} 的連結 {dests} 找不到對應的標題，只更新路徑",
            en: "• No matching headings were found for these links in {path}, so only their \
                 paths will be updated: {dests}",
            ja: "・{path} のリンク {dests} に対応する見出しが見つからないため、パスだけを更新します",
        },
    }

    pub(crate) enum Outcome {
        Moved { blocks: usize, documents: usize, links: usize } => {
            zh: "已搬移 {blocks} 個段落，更新了 {documents} 份文件中的 {links} 個連結",
            en: "Moved {moved} and updated {changed} in {places}" with (
                moved = counted(blocks, "block", "blocks"),
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{blocks} 個のブロックを移動し、{documents} 件のドキュメントにある {links} 件の\
                 リンクを更新しました",
        },
        Split { sections: usize, documents: usize, links: usize } => {
            zh: "已拆成 {sections} 份新文件，更新了 {documents} 份文件中的 {links} 個連結",
            en: "Split into {created} and updated {changed} in {places}" with (
                created = counted(sections, "new document", "new documents"),
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{sections} 件の新しいドキュメントに分割し、{documents} 件のドキュメントにある \
                 {links} 件のリンクを更新しました",
        },
        Merged { merged: usize, documents: usize, links: usize } => {
            zh: "已把 {merged} 份文件合成一份，更新了 {documents} 份文件中的 {links} 個連結",
            en: "Merged {sources} into one and updated {changed} in {places}" with (
                sources = counted(merged, "document", "documents"),
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{merged} 件のドキュメントを 1 件に結合し、{documents} 件のドキュメントにある \
                 {links} 件のリンクを更新しました",
        },
        Recycled { count: usize } => {
            zh: "{count} 份原檔已移到資源回收筒",
            en: if one(count) "1 original file was moved to the Recycle Bin"
                else "{count} original files were moved to the Recycle Bin",
            ja: "元のファイル {count} 件をごみ箱に移動しました",
        },
        Kept { count: usize } => {
            zh: "{count} 份原檔還在原處",
            en: if one(count) "1 original file is still in its original location"
                else "{count} original files are still in their original locations",
            ja: "元のファイル {count} 件は元の場所に残っています",
        },
        Destroyed { count: usize } => {
            zh: "{count} 份原檔已直接刪除",
            en: if one(count) "1 original file was permanently deleted"
                else "{count} original files were permanently deleted",
            ja: "元のファイル {count} 件はごみ箱に入らず、完全に削除されました",
        },
        Skipped { count: usize } => {
            zh: "{count} 份文件沒有更新",
            en: if one(count) "1 document wasn't updated"
                else "{count} documents weren't updated",
            ja: "{count} 件のドキュメントは更新していません",
        },
        KeptBecause { path: String, reason: Phrase } => {
            zh: "原檔還在 {path}：{reason}",
            en: "The original file is still at {path}: {reason}",
            ja: "元のファイルは {path} に残っています：{reason}",
        },
        SkippedBecause { path: String, reason: Phrase } => {
            zh: "沒有更新 {path}：{reason}",
            en: "{path} wasn't updated: {reason}",
            ja: "{path} は更新していません：{reason}",
        },
    }
}

#[cfg(test)]
mod tests {
    use voile_core::language::{Language, LanguageChoice};

    use super::{Confirm, Effect, Outcome};
    use crate::i18n::{Clauses, apply};

    fn changes(count: usize) -> [String; 3] {
        let path = || "a.md".to_owned();
        [
            Confirm::ChangeAndRelink {
                path: path(),
                what: Effect::Gives { blocks: count },
                links: count,
            },
            Confirm::ChangeAndRelink {
                path: path(),
                what: Effect::Lists { sections: count },
                links: count,
            },
            Confirm::Total {
                documents: count,
                links: count,
            },
        ]
        .map(|line| line.to_string())
    }

    fn summary(count: usize) -> String {
        Clauses(vec![
            Outcome::Merged {
                merged: 2,
                documents: count,
                links: count,
            }
            .into(),
            Outcome::Recycled { count }.into(),
            Outcome::Kept { count }.into(),
            Outcome::Destroyed { count }.into(),
            Outcome::Skipped { count }.into(),
        ])
        .to_string()
    }

    #[test]
    fn each_change_reads_as_one_sentence() {
        apply(LanguageChoice::Fixed(Language::English));
        assert_eq!(
            changes(1),
            [
                "• a.md: Move 1 block out, and update 1 link",
                "• a.md: Replace 1 section with a list of links to the new documents, and update \
                 1 link",
                "In total, 1 link in 1 document will be updated.",
            ]
        );
        assert_eq!(
            changes(2)[0],
            "• a.md: Move 2 blocks out, and update 2 links"
        );
        apply(LanguageChoice::Fixed(Language::Japanese));
        assert_eq!(
            changes(2)[0],
            "・a.md：2 個のブロックをここから移動、2 件のリンクを更新"
        );
    }

    #[test]
    fn the_result_of_a_merge_reads_as_one_sentence() {
        apply(LanguageChoice::Fixed(Language::English));
        assert_eq!(
            summary(1),
            "Merged 2 documents into one and updated 1 link in 1 document; 1 original file was \
             moved to the Recycle Bin; 1 original file is still in its original location; 1 \
             original file was permanently deleted; 1 document wasn't updated"
        );
        assert!(summary(3).contains("; 3 original files are still in their original locations; "));
        apply(LanguageChoice::Fixed(Language::Japanese));
        assert!(summary(1).starts_with(
            "2 件のドキュメントを 1 件に結合し、1 件のドキュメントにある 1 件のリンクを更新しました；\
             元のファイル 1 件をごみ箱に移動しました；"
        ));
    }
}
