use super::tagging::named;
use super::{List, Phrase, Quoted, counted, messages};

messages! {
    pub(crate) enum Panel {
        SelectAll => {
            zh: "全選目前結果",
            en: "Select all current results",
            ja: "現在の結果をすべて選択",
        },
        Clear => { zh: "清除選取", en: "Clear selection", ja: "選択を解除" },
        Selected { count: usize } => {
            zh: "已選 {count} 份",
            en: "{count} selected",
            ja: "{count} 件を選択中",
        },
        SelectedOutside { count: usize, outside: usize } => {
            zh: "已選 {count} 份（其中 {outside} 份不在目前結果）",
            en: "{count} selected ({outside} not in the current results)",
            ja: "{count} 件を選択中（うち {outside} 件は現在の結果にありません）",
        },
        Actions => {
            zh: "對已選的文件",
            en: "Selected documents",
            ja: "選択したドキュメント",
        },
        AddTags => { zh: "新增標籤…", en: "Add tags…", ja: "タグを追加…" },
        RemoveTags => { zh: "移除標籤…", en: "Remove tags…", ja: "タグを削除…" },
        Archive => { zh: "歸檔", en: "Archive", ja: "アーカイブ" },
        Unarchive => { zh: "取消歸檔", en: "Unarchive", ja: "アーカイブ解除" },
        Replace => { zh: "取代文字…", en: "Replace text…", ja: "テキストを置換…" },
        Merge => { zh: "合併…", en: "Merge…", ja: "結合…" },
        Running => { zh: "處理中…", en: "Working…", ja: "処理中…" },
        AddTagsInput => {
            zh: "要新增的標籤，按 Enter",
            en: "Enter tags to add, then press Enter",
            ja: "追加するタグを入力して Enter",
        },
        RemoveTagsInput => {
            zh: "要移除的標籤，按 Enter",
            en: "Enter tags to remove, then press Enter",
            ja: "削除するタグを入力して Enter",
        },
        TagsNote => {
            zh: "多個標籤以空白、逗號或頓號分開；含空白的標籤用引號包住。",
            en: "Separate tags with spaces or commas. Put tags that include spaces in quotation \
                 marks.",
            ja: "複数のタグは空白、コンマ、「、」で区切ります。空白を含むタグは引用符で囲んでくださ\
                 い。",
        },
        ExistingTags => {
            zh: "已選文件的標籤",
            en: "Tags on the selected documents",
            ja: "選択したドキュメントのタグ",
        },
        NoTags => { zh: "（沒有標籤）", en: "(no tags)", ja: "（タグなし）" },
        Tag { tag: String, count: usize } => {
            zh: "{tag}（{count}）",
            en: "{tag} ({count})",
            ja: "{tag}（{count}）",
        },
    }

    pub(crate) enum Confirm {
        AddTags { count: usize, tags: List<String> } => {
            zh: "對 {count} 份文件新增標籤「{tags}」？",
            en: "Add {named} to {documents}?" with (
                named = named(&Quoted(tags.0.clone())),
                documents = counted(count, "document", "documents"),
            ),
            ja: "{count} 件のドキュメントにタグ「{tags}」を追加しますか？",
        },
        RemoveTags { count: usize, tags: List<String> } => {
            zh: "從 {count} 份文件移除標籤「{tags}」？",
            en: "Remove {named} from {documents}?" with (
                named = named(&Quoted(tags.0.clone())),
                documents = counted(count, "document", "documents"),
            ),
            ja: "{count} 件のドキュメントからタグ「{tags}」を削除しますか？",
        },
        Archive { count: usize } => {
            zh: "將 {count} 份文件歸檔？",
            en: "Archive {documents}?" with (documents = counted(count, "document", "documents")),
            ja: "{count} 件のドキュメントをアーカイブしますか？",
        },
        Unarchive { count: usize } => {
            zh: "將 {count} 份文件取消歸檔？",
            en: "Unarchive {documents}?"
                with (documents = counted(count, "document", "documents")),
            ja: "{count} 件のドキュメントのアーカイブを解除しますか？",
        },
        Replace { count: usize, find: String, with: String, occurrences: usize } => {
            zh: "在 {count} 份文件中把「{find}」取代為「{with}」（共 {occurrences} 處）？",
            en: "Replace \"{find}\" with \"{with}\" in {documents} ({matches})?" with (
                documents = counted(count, "document", "documents"),
                matches = counted(occurrences, "match", "matches"),
            ),
            ja: "{count} 件のドキュメントで「{find}」を「{with}」に置換しますか？（合計 {occurrences} \
                 か所）",
        },
        NoUndo => {
            zh: "這個操作會直接寫入檔案，無法用 Ctrl+Z 復原。",
            en: "This writes directly to the files and can't be undone with Ctrl+Z.",
            ja: "ファイルに直接書き込むため、Ctrl+Z では元に戻せません。",
        },
        Held { count: usize } => {
            zh: "其中 {count} 份有未存的變更或草稿，會跳過（請先儲存或捨棄）。",
            en: if one(count) "1 of them has unsaved changes or a draft and will be skipped. Save \
                 or discard the changes first to include it."
                else "{count} of them have unsaved changes or drafts and will be skipped. Save or \
                 discard the changes first to include them.",
            ja: "このうち {count} 件は未保存の変更または下書きがあるため、スキップします。含めるには、\
                 先に保存または破棄してください。",
        },
        Submit => { zh: "確定", en: "Apply", ja: "適用" },
    }

    pub(crate) enum Replace {
        Find => { zh: "尋找", en: "Find", ja: "検索" },
        With => {
            zh: "取代為（可以留空）",
            en: "Replace with (can be left empty)",
            ja: "置換後のテキスト（空欄も可）",
        },
        Note => {
            zh: "完全相符、區分大小寫（不是正規表示式）；frontmatter 內的文字不會被取代。",
            en: "Finds the exact text and matches case (not a regular expression). Text in the \
                 front matter isn't replaced.",
            ja: "大文字と小文字を区別し、完全に一致するテキストを探します（正規表現ではありません）。\
                 フロントマター内のテキストは置換されません。",
        },
        Preview => { zh: "預覽", en: "Preview", ja: "プレビュー" },
        Loading => {
            zh: "預覽中…",
            en: "Loading preview…",
            ja: "プレビューを読み込み中…",
        },
        Failed { error: Phrase } => {
            zh: "無法預覽取代：{error}",
            en: "Couldn't preview the replacement: {error}",
            ja: "置換をプレビューできませんでした：{error}",
        },
        Nothing => {
            zh: "已選的文件中沒有找到這段文字。",
            en: "The text wasn't found in the selected documents.",
            ja: "選択したドキュメントにこのテキストは見つかりませんでした。",
        },
        Unmatched { count: usize } => {
            zh: "另有 {count} 份沒有命中。",
            en: if one(count) "1 other document has no matches."
                else "{count} other documents have no matches.",
            ja: "ほかの {count} 件に一致する箇所はありません。",
        },
        Held => {
            zh: "有未存的變更或草稿，不會取代（請先儲存或捨棄）",
            en: "It has unsaved changes or a draft, so its text won't be replaced. Save or \
                 discard the changes first.",
            ja: "未保存の変更または下書きがあるため、置換しません。先に保存または破棄してください。",
        },
        Submit { documents: usize, occurrences: usize } => {
            zh: "取代 {documents} 份文件中的 {occurrences} 處…",
            en: "Replace {matches} in {places}…" with (
                matches = counted(occurrences, "match", "matches"),
                places = counted(documents, "document", "documents"),
            ),
            ja: "{documents} 件のドキュメントで {occurrences} か所を置換…",
        },
        Matches { name: String, count: usize } => {
            zh: "{name}　命中 {count} 處",
            en: "{name} · {matches}" with (matches = counted(count, "match", "matches")),
            ja: "{name}　{count} か所一致",
        },
        MoreMatches { count: usize } => {
            zh: "…還有 {count} 處",
            en: "…and {count} more",
            ja: "…ほか {count} か所",
        },
        ChangeStart => { zh: "［", en: "[", ja: "［" },
        ChangeEnd => { zh: "］", en: "]", ja: "］" },
        Removed => { zh: "（刪除）", en: "(deleted)", ja: "（削除）" },
        Document { title: String, place: String } => {
            zh: "{title}（{place}）",
            en: "{title} ({place})",
            ja: "{title}（{place}）",
        },
    }

    pub(crate) enum Outcome {
        AddedTags { counts: List<Count> } => {
            zh: "新增標籤：{counts}",
            en: "Add tags: {counts}",
            ja: "タグの追加：{counts}",
        },
        RemovedTags { counts: List<Count> } => {
            zh: "移除標籤：{counts}",
            en: "Remove tags: {counts}",
            ja: "タグの削除：{counts}",
        },
        Archived { counts: List<Count> } => {
            zh: "歸檔：{counts}",
            en: "Archive: {counts}",
            ja: "アーカイブ：{counts}",
        },
        Unarchived { counts: List<Count> } => {
            zh: "取消歸檔：{counts}",
            en: "Unarchive: {counts}",
            ja: "アーカイブ解除：{counts}",
        },
        Replaced { counts: List<Count> } => {
            zh: "取代文字：{counts}",
            en: "Replace text: {counts}",
            ja: "テキストの置換：{counts}",
        },
        CannotAddTags { error: Phrase } => {
            zh: "無法新增標籤：{error}",
            en: "Couldn't add tags: {error}",
            ja: "タグを追加できませんでした：{error}",
        },
        CannotRemoveTags { error: Phrase } => {
            zh: "無法移除標籤：{error}",
            en: "Couldn't remove tags: {error}",
            ja: "タグを削除できませんでした：{error}",
        },
        CannotArchive { error: Phrase } => {
            zh: "無法歸檔：{error}",
            en: "Couldn't archive: {error}",
            ja: "アーカイブできませんでした：{error}",
        },
        CannotUnarchive { error: Phrase } => {
            zh: "無法取消歸檔：{error}",
            en: "Couldn't unarchive: {error}",
            ja: "アーカイブを解除できませんでした：{error}",
        },
        CannotReplace { error: Phrase } => {
            zh: "無法取代文字：{error}",
            en: "Couldn't replace text: {error}",
            ja: "テキストを置換できませんでした：{error}",
        },
        SkippedDocument { name: String, reason: Phrase } => {
            zh: "跳過 {name}：{reason}",
            en: "Skipped {name}: {reason}",
            ja: "{name} をスキップ：{reason}",
        },
        Dismiss => { zh: "關閉", en: "Close", ja: "閉じる" },
    }

    pub(crate) enum Count {
        Changed { documents: usize } => {
            zh: "成功 {documents} 份",
            en: "{changed} updated" with (changed = counted(documents, "document", "documents")),
            ja: "成功 {documents} 件",
        },
        Replaced { documents: usize, occurrences: usize } => {
            zh: "成功 {documents} 份（共 {occurrences} 處）",
            en: "{changed} updated ({matches})" with (
                changed = counted(documents, "document", "documents"),
                matches = counted(occurrences, "match", "matches"),
            ),
            ja: "成功 {documents} 件（合計 {occurrences} か所）",
        },
        Unchanged { documents: usize } => {
            zh: "沒有變動 {documents} 份",
            en: "{documents} unchanged",
            ja: "変更なし {documents} 件",
        },
        Skipped { documents: usize } => {
            zh: "跳過 {documents} 份",
            en: "{documents} skipped",
            ja: "スキップ {documents} 件",
        },
    }
}

#[cfg(test)]
mod tests {
    use voile_core::language::{Language, LanguageChoice};

    use super::{Confirm, Count, List, Outcome};
    use crate::i18n::apply;

    fn outcome(documents: usize, occurrences: usize) -> Outcome {
        let changed = Count::Replaced {
            documents,
            occurrences,
        };
        let unchanged = Count::Unchanged { documents: 1 };
        let skipped = Count::Skipped { documents: 2 };
        Outcome::Replaced {
            counts: List(vec![changed, unchanged, skipped]),
        }
    }

    fn question(tags: &[&str], count: usize) -> Confirm {
        let tags = List(tags.iter().map(|&tag| tag.to_owned()).collect());
        Confirm::AddTags { count, tags }
    }

    #[test]
    fn results_join_every_count() {
        apply(LanguageChoice::Fixed(Language::English));
        assert_eq!(
            outcome(1, 3),
            "Replace text: 1 document updated (3 matches), 1 unchanged, 2 skipped"
        );
        apply(LanguageChoice::Fixed(Language::Japanese));
        assert_eq!(
            outcome(1, 3),
            "テキストの置換：成功 1 件（合計 3 か所）、変更なし 1 件、スキップ 2 件"
        );
    }

    #[test]
    fn questions_follow_the_number_of_tags_and_documents() {
        apply(LanguageChoice::Fixed(Language::English));
        assert_eq!(question(&["red"], 3), "Add the tag \"red\" to 3 documents?");
        assert_eq!(
            question(&["red", "blue"], 1),
            "Add the tags \"red\", \"blue\" to 1 document?"
        );
    }
}
