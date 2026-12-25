use super::{Phrase, counted, messages};

messages! {
    pub(crate) enum Repair {
        Title => { zh: "修復連結", en: "Repair link", ja: "リンクを修復" },
        FileLost { name: String } => {
            zh: "找不到檔案「{name}」",
            en: "The file \"{name}\" wasn't found",
            ja: "ファイル「{name}」が見つかりません",
        },
        HeadingLost { name: String, heading: String } => {
            zh: "在「{name}」裡找不到標題「{heading}」",
            en: "The heading \"{heading}\" wasn't found in \"{name}\"",
            ja: "「{name}」に見出し「{heading}」が見つかりません",
        },
        Note { links: usize } => {
            zh: "書庫裡有 {links} 個連結連到這裡，會一起修復。寫入前會先列出來讓你確認。",
            en: if one(links) "1 link in the library points here and will be repaired. You can \
                 review the change before it's written."
                else "{links} links in the library point here and will be repaired together. \
                 You can review the changes before they're written.",
            ja: "ライブラリにある {links} 件のリンクがここを指していて、まとめて修復します。書き込\
                 む前に一覧で確認できます。",
        },
        PickDocument => {
            zh: "改連到哪一份文件？",
            en: "Which document do you want to link to instead?",
            ja: "どのドキュメントにリンクし直しますか？",
        },
        PickHeading => {
            zh: "改連到哪一個標題？",
            en: "Which heading do you want to link to instead?",
            ja: "どの見出しにリンクし直しますか？",
        },
        NoDocuments => {
            zh: "書庫裡沒有檔名相同或相近的文件。要改連到別的檔案，請直接編輯連結。",
            en: "No documents in the library have the same or a similar file name. To link to a \
                 different file, edit the link directly.",
            ja: "ライブラリに、ファイル名が同じか似ているドキュメントはありません。別のファイルに\
                 リンクするには、リンクを直接編集してください。",
        },
        NoHeadings => {
            zh: "這份文件裡沒有相近的標題。要改連到別的標題，請直接編輯連結。",
            en: "This document has no similar headings. To link to a different heading, edit the \
                 link directly.",
            ja: "このドキュメントに似ている見出しはありません。別の見出しにリンクするには、リンク\
                 を直接編集してください。",
        },
        Omitted { count: usize } => {
            zh: "另外還有 {count} 個比較不像的沒有列出。",
            en: if one(count) "1 less similar result isn't listed."
                else "{count} less similar results aren't listed.",
            ja: "ほかに、あまり似ていない候補が {count} 件あります（表示していません）。",
        },
        SameName => { zh: "檔名相同", en: "Same file name", ja: "同じファイル名" },
        Create => {
            zh: "建立缺少的文件…",
            en: "Create missing document…",
            ja: "見つからないドキュメントを作成…",
        },
        CreateNote => {
            zh: "在連結指向的位置建立空白文件，連結不用改。",
            en: "Create a blank document where the link points. The link doesn't need to change.",
            ja: "リンク先の場所に空のドキュメントを作成します。リンクの変更は不要です。",
        },
        CannotCreate { error: Phrase } => {
            zh: "不能建立：{error}",
            en: "Can't create: {error}",
            ja: "作成できません：{error}",
        },
        Back => { zh: "返回", en: "Back", ja: "戻る" },
        Submit { links: usize } => {
            zh: "修復 {links} 個連結",
            en: "Repair {count}" with (count = counted(links, "link", "links")),
            ja: "{links} 件のリンクを修復",
        },
        CreateAndOpen => { zh: "建立並開啟", en: "Create and open", ja: "作成して開く" },
        Finish => { zh: "完成", en: "Done", ja: "完了" },
    }

    pub(crate) enum Busy {
        Listing => {
            zh: "正在找相近的檔案或標題…",
            en: "Finding similar files or headings…",
            ja: "似ているファイルや見出しを検索中…",
        },
        Planning => {
            zh: "正在找出要更新的連結…",
            en: "Finding links to update…",
            ja: "更新するリンクを確認中…",
        },
        Repairing => { zh: "正在更新連結…", en: "Updating links…", ja: "リンクを更新中…" },
        Creating => { zh: "正在建立…", en: "Creating…", ja: "作成中…" },
    }

    pub(crate) enum Confirm {
        Replacement { name: String } => {
            zh: "改連到「{name}」",
            en: "Link to \"{name}\" instead",
            ja: "「{name}」にリンクし直します",
        },
        Effect { documents: usize, links: usize } => {
            zh: "會更新 {documents} 份文件中的 {links} 個連結，只改連結目標，連結文字不變：",
            en: "This will update {changed} in {places}. Only the target changes, not the link \
                 text:" with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{documents} 件のドキュメントにある {links} 件のリンクを更新します。リンク先だけを変\
                 更し、リンクの文字は変わりません：",
        },
        Nothing => {
            zh: "沒有可以更新的文件。",
            en: "There are no documents to update.",
            ja: "更新できるドキュメントはありません。",
        },
        Links { count: usize } => {
            zh: "{count} 個連結",
            en: "{links}" with (links = counted(count, "link", "links")),
            ja: "リンク {count} 件",
        },
        HeadingsLost { count: usize } => {
            zh: "新文件裡沒有其中 {count} 個連結指定的標題，修復後還會列在「找不到標題」，可以再修一次。",
            en: if one(count) "1 of these links points to a heading that the new document doesn't \
                 have. After the repair, it will be listed as \"Heading not found\", and you can \
                 repair it again."
                else "{count} of these links point to headings that the new document doesn't \
                 have. After the repair, they will be listed as \"Heading not found\", and you \
                 can repair them again.",
            ja: "このうち {count} 件のリンクが指定する見出しは、新しいドキュメントにありません。修復\
                 後は「見出しが見つかりません」と表示され、もう一度修復できます。",
        },
        LeftOut => {
            zh: "不會更新的部分",
            en: "What won't be updated",
            ja: "更新されないもの",
        },
        NoUndo => {
            zh: "會直接寫入檔案，無法用 Ctrl+Z 復原。",
            en: "This writes directly to the files and can't be undone with Ctrl+Z.",
            ja: "ファイルに直接書き込むため、Ctrl+Z では元に戻せません。",
        },
    }

    pub(crate) enum Creation {
        Document => {
            zh: "會建立這份空白文件：",
            en: "This blank document will be created:",
            ja: "次の空のドキュメントを作成します：",
        },
        Folders => {
            zh: "這些資料夾還不存在，會一起建立：",
            en: "Folders that don't exist yet and will be created too:",
            ja: "まだ存在しない次のフォルダーも作成します：",
        },
        HeadingsLost { count: usize } => {
            zh: "有 {count} 個連結指定了標題，空白文件還沒有那些標題，建立後會變成「找不到標題」。",
            en: if one(count) "1 link points to a heading, which the blank document won't have \
                 yet. After the document is created, the link will be listed as \"Heading not \
                 found\"."
                else "{count} links point to headings, which the blank document won't have yet. \
                 After the document is created, the links will be listed as \"Heading not \
                 found\".",
            ja: "{count} 件のリンクが見出しを指定しています。空のドキュメントにその見出しはまだない\
                 ため、作成後は「見出しが見つかりません」と表示されます。",
        },
        NoUndo => {
            zh: "不會覆蓋既有的檔案。建立檔案無法用 Ctrl+Z 復原。",
            en: "Existing files won't be overwritten. Creating files can't be undone with Ctrl+Z.",
            ja: "既存のファイルは上書きしません。ファイルの作成は Ctrl+Z では元に戻せません。",
        },
    }

    pub(crate) enum Outcome {
        Repaired { documents: usize, links: usize } => {
            zh: "已修復 {documents} 份文件中的 {links} 個連結",
            en: "Repaired {changed} in {places}" with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{documents} 件のドキュメントにある {links} 件のリンクを修復しました",
        },
        PartlyRepaired { documents: usize, links: usize, skipped: usize } => {
            zh: "已修復 {documents} 份文件中的 {links} 個連結；{skipped} 份沒有更新",
            en: if one(skipped) "Repaired {changed} in {places}; 1 document wasn't updated"
                else "Repaired {changed} in {places}; {skipped} documents weren't updated" with (
                changed = counted(links, "link", "links"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{documents} 件のドキュメントにある {links} 件のリンクを修復しました；{skipped} 件は更\
                 新していません",
        },
        NotRepaired { error: Phrase } => {
            zh: "沒有修復連結：{error}",
            en: "Couldn't repair links: {error}",
            ja: "リンクを修復できませんでした：{error}",
        },
        NotCreated { error: Phrase } => {
            zh: "沒有建立文件：{error}",
            en: "Couldn't create the document: {error}",
            ja: "ドキュメントを作成できませんでした：{error}",
        },
        LeftOut => {
            zh: "沒有更新的部分",
            en: "What wasn't updated",
            ja: "更新されなかったもの",
        },
        Unchecked => { zh: "沒有勾選", en: "Not selected", ja: "選択されていません" },
        Unwritable { count: usize } => {
            zh: "有 {count} 個連結的寫法無法自動改寫，請自己修改",
            en: if one(count) "1 link is written in a way that can't be updated automatically. \
                 Edit it yourself."
                else "{count} links are written in a way that can't be updated automatically. \
                 Edit them yourself.",
            ja: "{count} 件のリンクは自動で書き換えられない書き方です。手動で編集してください。",
        },
    }
}

#[cfg(test)]
mod tests {
    use voile_core::language::{Language, LanguageChoice};

    use super::Outcome;
    use crate::i18n::apply;

    #[test]
    fn english_counts_agree_in_the_whole_sentence() {
        apply(LanguageChoice::Fixed(Language::English));
        let repaired = |documents, links, skipped| Outcome::PartlyRepaired {
            documents,
            links,
            skipped,
        };
        assert_eq!(
            repaired(1, 2, 1),
            "Repaired 2 links in 1 document; 1 document wasn't updated"
        );
        assert_eq!(
            repaired(2, 1, 3),
            "Repaired 1 link in 2 documents; 3 documents weren't updated"
        );
    }
}
