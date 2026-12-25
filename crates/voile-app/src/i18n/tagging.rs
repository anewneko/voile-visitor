use super::{Phrase, Quoted, messages};

messages! {
    pub(crate) enum Bar {
        AddTip => { zh: "新增標籤", en: "Add tag", ja: "タグを追加" },
        FilterTip => {
            zh: "用這個標籤搜尋書庫",
            en: "Search the library for this tag",
            ja: "このタグでライブラリを検索",
        },
        RemoveTip => { zh: "移除這個標籤", en: "Remove this tag", ja: "このタグを削除" },
        Archive => { zh: "歸檔", en: "Archive", ja: "アーカイブ" },
        ArchiveTip => {
            zh: "在 frontmatter 加上 archived: true；歸檔的文件預設不出現在搜尋與標籤列表",
            en: "Add archived: true to the front matter. By default, archived documents don't \
                 appear in search or the tag list.",
            ja: "フロントマターに archived: true を追加します。アーカイブ済みのドキュメントは、\
                 既定では検索とタグの一覧に表示されません。",
        },
        Unarchive => { zh: "取消歸檔", en: "Unarchive", ja: "アーカイブ解除" },
        UnarchiveTip => {
            zh: "拿掉 frontmatter 的 archived，讓文件回到搜尋與標籤列表",
            en: "Remove archived from the front matter to show the document in search and the \
                 tag list again",
            ja: "フロントマターの archived を削除し、検索とタグの一覧に再び表示します",
        },
    }

    pub(crate) enum Picker {
        Input => { zh: "選擇或輸入標籤", en: "Choose or enter a tag", ja: "タグを選択または入力" },
        Empty => {
            zh: "還沒有任何標籤，輸入名稱後按 Enter 新增。",
            en: "There are no tags yet. Enter a name, then press Enter to add it.",
            ja: "タグはまだありません。名前を入力して Enter を押すと追加します。",
        },
        AddTyped { tags: Quoted } => {
            zh: "新增{tags}",
            en: "Add {tags}",
            ja: "{tags}を追加",
        },
        Tag { name: String, documents: usize } => {
            zh: "{name}（{documents}）",
            en: "{name} ({documents})",
            ja: "{name}（{documents}）",
        },
    }

    pub(crate) enum Cloud {
        Title => {
            zh: "標籤（不含已歸檔的文件）",
            en: "Tags (excluding archived documents)",
            ja: "タグ（アーカイブ済みのドキュメントを除く）",
        },
    }

    pub(crate) enum Notice {
        Added { tags: Quoted } => {
            zh: "已新增標籤{tags}並寫入檔案",
            en: "{changed} added and saved to the file" with (changed = changed(tags)),
            ja: "タグ{tags}を追加し、ファイルに保存しました",
        },
        AddedUnsaved { tags: Quoted } => {
            zh: "已新增標籤{tags}，儲存後才會寫入檔案",
            en: "{changed} added. Save the document to update the file."
                with (changed = changed(tags)),
            ja: "タグ{tags}を追加しました。保存するとファイルに反映されます。",
        },
        AlreadyAdded { tags: Quoted } => {
            zh: "已經有標籤{tags}",
            en: "This document already has {named}" with (named = named(tags)),
            ja: "タグ{tags}はすでに付いています",
        },
        Removed { tags: Quoted } => {
            zh: "已移除標籤{tags}並寫入檔案",
            en: "{changed} removed and the file was saved" with (changed = changed(tags)),
            ja: "タグ{tags}を削除し、ファイルに保存しました",
        },
        RemovedUnsaved { tags: Quoted } => {
            zh: "已移除標籤{tags}，儲存後才會寫入檔案",
            en: "{changed} removed. Save the document to update the file."
                with (changed = changed(tags)),
            ja: "タグ{tags}を削除しました。保存するとファイルに反映されます。",
        },
        NothingToRemove { tags: Quoted } => {
            zh: "沒有標籤{tags}",
            en: "This document doesn't have {named}" with (named = named(tags)),
            ja: "タグ{tags}は付いていません",
        },
        Archived => {
            zh: "已歸檔並寫入檔案",
            en: "The document was archived and the file was saved",
            ja: "アーカイブし、ファイルに保存しました",
        },
        ArchivedUnsaved => {
            zh: "已歸檔，儲存後才會寫入檔案",
            en: "The document was archived. Save it to update the file.",
            ja: "アーカイブしました。保存するとファイルに反映されます。",
        },
        AlreadyArchived => {
            zh: "這份文件已經歸檔",
            en: "This document is already archived",
            ja: "このドキュメントはすでにアーカイブ済みです",
        },
        Unarchived => {
            zh: "已取消歸檔並寫入檔案",
            en: "The document was unarchived and the file was saved",
            ja: "アーカイブを解除し、ファイルに保存しました",
        },
        UnarchivedUnsaved => {
            zh: "已取消歸檔，儲存後才會寫入檔案",
            en: "The document was unarchived. Save it to update the file.",
            ja: "アーカイブを解除しました。保存するとファイルに反映されます。",
        },
        NotArchived => {
            zh: "這份文件沒有歸檔",
            en: "This document isn't archived",
            ja: "このドキュメントはアーカイブされていません",
        },
        Failed { error: Phrase } => {
            zh: "無法修改：{error}",
            en: "Couldn't make the change: {error}",
            ja: "変更できませんでした：{error}",
        },
    }
}

pub(super) fn named(tags: &Quoted) -> String {
    let noun = if tags.0.len() == 1 { "tag" } else { "tags" };
    format!("the {noun} {tags}")
}

fn changed(tags: &Quoted) -> String {
    let (noun, verb) = if tags.0.len() == 1 {
        ("tag", "was")
    } else {
        ("tags", "were")
    };
    format!("The {noun} {tags} {verb}")
}

#[cfg(test)]
mod tests {
    use voile_core::language::{Language, LanguageChoice};

    use super::{Notice, Quoted};
    use crate::i18n::apply;

    fn quoted(tags: &[&str]) -> Quoted {
        Quoted(tags.iter().map(|&tag| tag.to_owned()).collect())
    }

    #[test]
    fn english_messages_follow_the_number_of_tags() {
        apply(LanguageChoice::Fixed(Language::English));
        let added = |tags| Notice::Added { tags: quoted(tags) };
        assert_eq!(
            added(&["red"]),
            "The tag \"red\" was added and saved to the file"
        );
        assert_eq!(
            added(&["red", "blue"]),
            "The tags \"red\", \"blue\" were added and saved to the file"
        );
        let tags = quoted(&["red", "blue"]);
        assert_eq!(
            Notice::NothingToRemove { tags },
            "This document doesn't have the tags \"red\", \"blue\""
        );
    }
}
