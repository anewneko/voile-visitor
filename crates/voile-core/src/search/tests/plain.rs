use super::{SearchQuery, Shelf, search_concealed};
use crate::search::snippet::Snippet;
use crate::search::{find_terms, terms};

fn plain(body: &str, query: &str) -> Snippet {
    let terms = terms(query);
    let first = find_terms(body, &terms).first().copied();
    Snippet::plain(body, first.map_or(0, |range| range.start), first, &terms)
}

fn shown(body: &str, query: &str) -> (String, Vec<String>) {
    let snippet = plain(body, query);
    let marked = |range: &std::ops::Range<usize>| snippet.text[range.clone()].to_owned();
    let marks = snippet.marks.iter().map(marked).collect();
    (snippet.text, marks)
}

fn check(body: &str, query: &str, text: &str, marks: &[&str]) {
    let (found, marked) = shown(body, query);
    assert_eq!(found, text, "{body:?} {query:?}");
    assert_eq!(marked, marks, "{body:?} {query:?}");
}

#[test]
fn tables_show_only_the_cells() {
    let table = "| 名稱 | 用途 |\n|------|:----:|\n| 番茄 | **澆水** |\n|蔥|蒜|\n";
    check(table, "番茄", "番茄 澆水 蔥 蒜", &["番茄"]);
    check(table, "名稱", "名稱 用途 番茄 澆水 蔥 蒜", &["名稱"]);
    check(table, "澆水", "番茄 澆水 蔥 蒜", &["澆水"]);
}

#[test]
fn headings_lists_quotes_and_rules_lose_their_markers() {
    check(
        "## 澆水 ##\n\n- [ ] 早上\n- [x] 晚上\n  1. 陽台\n\n---\n\n> 引言\n> 下一行\n",
        "澆水",
        "澆水 早上 晚上 陽台 引言 下一行",
        &["澆水"],
    );
    check("標題\n===\n\n內文\n", "標題", "標題 內文", &["標題"]);
    check("前\n\n* 甲\n* 乙\n", "乙", "乙", &["乙"]);
}

#[test]
fn emphasis_and_links_keep_only_their_text() {
    check(
        "這是**重點**、*斜體*、~~刪掉~~、***都有***，見[說明**書**](a.md \"標 題\")。",
        "重點",
        "這是重點、斜體、刪掉、都有，見說明書。",
        &["重點"],
    );
    check(
        "前面**很重要的**事，![圖片說明](a.png)與<https://a.example>",
        "重要",
        "前面很重要的事，圖片說明與https://a.example",
        &["重要"],
    );
    check(
        "參考[文件][甲]與腳註[^1]。\n\n[甲]: b.md\n\n[^1]: 註解\n",
        "文件",
        "參考文件與腳註。 註解",
        &["文件"],
    );
}

#[test]
fn every_visible_occurrence_is_marked_in_place() {
    check(
        "**水**，水與`水`，重**點**與重點",
        "水 重點",
        "水，水與水，重點與重點",
        &["水", "水", "水", "重點", "重點"],
    );
    check("a  **b  c** B", "「b  c」", "a b c B", &["b c"]);
}

#[test]
fn escapes_and_entities_show_the_character() {
    check(
        r"價格 \*特價\* A&amp;B 100\%",
        "特價",
        "價格 *特價* A&B 100%",
        &["特價"],
    );
    check("A&amp;B", "amp", "A&amp;B", &["amp"]);
}

#[test]
fn code_is_shown_as_written() {
    check(
        "用 `**p = *q;` 與 ``a`b``\n\n```c\n// ## 註解 | 甲 |\nint **p; /* [x](y) */\n```\n\n    # 縮排 **碼**\n",
        "p",
        "用 **p = *q; 與 a`b // ## 註解 | 甲 | int **p; /* [x](y) */ # 縮排 **碼**",
        &["p", "p"],
    );
    check(
        "```sh\nls | grep '**'\n```\n",
        "grep",
        "ls | grep '**'",
        &["grep"],
    );
}

#[test]
fn searched_symbols_stay_visible() {
    check(
        "這是**重點**與*斜體*和**粗體**",
        "**",
        "這是**重點**與斜體和**粗體**",
        &["**", "**", "**", "**"],
    );
    check("前\n\n## 標題\n", "##", "## 標題", &["##"]);
    check(
        "| 甲 | 乙 |\n|----|----|\n",
        "|",
        "| 甲 | 乙 | |----|----|",
        &["|", "|", "|", "|", "|", "|"],
    );
    check("| 甲 |\n|----|\n", "|----|", "|----|", &["|----|"]);
    check("- [ ] 待辦\n", "\"[ ]\"", "- [ ] 待辦", &["[ ]"]);
    check(r"a \* b", r"\*", r"a \* b", &[r"\*"]);
}

#[test]
fn a_first_hit_out_of_sight_shows_the_markup_holding_it() {
    check(
        "見[說明](guide.md)與[另一份](guide.md)",
        "guide",
        "見[說明](guide.md)與另一份",
        &["guide"],
    );
    check(
        "---\ntitle: 筆記\ntags: [旅行]\n---\n# 京都\n",
        "旅行",
        "tags: [旅行] 京都",
        &["旅行"],
    );
    check(
        "[甲]\n\n[甲]: guide.md \"題\"\n\n後面\n",
        "guide",
        "[甲]: guide.md \"題\" 後面",
        &["guide"],
    );
    check(
        "```rust\nlet a;\n```\n",
        "rust",
        "```rust let a;",
        &["rust"],
    );
}

#[test]
fn html_is_shown_as_written_except_line_breaks() {
    check(
        "按 <kbd>Ctrl</kbd> 鍵<br>下一行\n\n<!-- 備註 -->\n",
        "鍵",
        "按 <kbd>Ctrl</kbd> 鍵 下一行 <!-- 備註 -->",
        &["鍵"],
    );
}

#[test]
fn private_content_is_reported_without_its_markers() {
    let snippet = plain(
        "帳號 admin 密碼：>!hunt er2!<。`>!碼!<`\n\n# 標題 >!甲!<\n",
        "admin",
    );
    assert_eq!(
        snippet.text,
        "帳號 admin 密碼：hunt er2。>!碼!< 標題 >!甲!<"
    );
    let private: Vec<&str> = snippet
        .private
        .iter()
        .map(|range| &snippet.text[range.clone()])
        .collect();
    assert_eq!(private, ["hunt er2"]);
    check(">!hunter2!< 後", "hunter", "hunter2 後", &["hunter"]);
    check("甲 >!乙!< 丙", ">!", "甲 >!乙!< 丙", &[">!"]);
    let marked = plain("甲 >!乙!< 丙", ">!");
    assert_eq!(&marked.text[marked.private[0].clone()], "乙");
}

#[test]
fn long_text_is_cut_around_the_hit() {
    let body = format!(
        "第一行\n{}**命中**{}\n",
        "**前**".repeat(50),
        "後".repeat(200)
    );
    let snippet = plain(&body, "命中");
    let expected = format!("…{}命中{}…", "前".repeat(30), "後".repeat(88));
    assert_eq!(snippet.text, expected);
    assert_eq!(snippet.marks.len(), 1);
    assert_eq!(&snippet.text[snippet.marks[0].clone()], "命中");
}

#[test]
fn text_without_markup_is_the_same_as_the_source() {
    for body in [
        "甲乙\n\n  丙丁\r\n戊",
        "一段文字，乙在中間。\n第二行，還有乙。\n",
        &format!("{}乙{}", "前 後".repeat(40), "一 二 三".repeat(60)),
    ] {
        let terms = terms("乙");
        let at = body.find('乙').unwrap();
        let first = find_terms(body, &terms).first().copied();
        let source = Snippet::around(body, at, &terms);
        assert_eq!(Snippet::plain(body, at, first, &terms), source);
    }
}

#[test]
fn odd_documents_do_not_panic() {
    for body in [
        "",
        "---",
        "\u{feff}---\ntitle: 甲\n---\n",
        "![](a.png)",
        "**甲",
        "`",
        "````",
        "[甲](",
        ">!甲",
        "| 甲\n|-",
        "&#0;&nbsp;&copy;",
        "\u{91}甲\u{92}",
    ] {
        for query in ["甲", "**", "`", "a", "&", "|", "---", ">!"] {
            let snippet = plain(body, query);
            for range in snippet.marks.iter().chain(&snippet.private) {
                assert!(snippet.text.get(range.clone()).is_some(), "{body:?}");
            }
        }
    }
}

#[test]
fn only_concealed_search_keeps_the_markdown_source() {
    let shelf = Shelf::new("plain", 1);
    shelf.write(
        0,
        "a.md",
        "| 名稱 | 說明 |\n|------|------|\n| **主機** | >!hunter2!< |\n\n## 其他\n",
    );
    shelf.scan();
    let hit = &shelf.search("主機").hits[0];
    assert_eq!(hit.snippet.text, "主機 hunter2 其他");
    assert_eq!(&hit.snippet.text[hit.snippet.private[0].clone()], "hunter2");
    let concealed = search_concealed(&shelf.registry, &SearchQuery::new("主機"), 50);
    assert_eq!(
        concealed.hits[0].snippet.text,
        "| **主機** | >!（已遮蔽）!< | ## 其他"
    );
    assert_eq!(concealed.hits[0].snippet.private, []);
}
