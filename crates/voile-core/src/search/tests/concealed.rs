use super::{SearchQuery, Shelf, search};
use crate::search::search_concealed;

#[test]
fn concealed_search_ignores_private_content_but_normal_search_finds_it() {
    let shelf = Shelf::new("concealed", 1);
    shelf.write(
        0,
        "a.md",
        "# 主機 >!祕密標題!<\n\n帳號：admin\n密碼：>!hunter2!<\n\n`>!程式碼!<`\n\n```\nport=22 key=>!k3y!<\n```\n",
    );
    shelf.write(0, "b.md", "# 其他\n\nhunter 不完整\n");
    shelf.scan();
    let concealed = |text: &str| search_concealed(&shelf.registry, &SearchQuery::new(text), 50);
    assert_eq!(shelf.found("hunter2"), ["a.md"]);
    assert_eq!(concealed("hunter2").total, 0);
    assert_eq!(concealed("祕密標題").total, 0);
    assert_eq!(concealed("hunter2 admin").total, 0);
    let hits = concealed("admin").hits;
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].snippet.text.contains("hunter2"));
    assert_eq!(
        hits[0].document.title.as_deref(),
        Some("主機 >!（已遮蔽）!<")
    );
    assert_eq!(hits[0].section, ["主機 >!（已遮蔽）!<"]);
    let near = concealed("密碼").hits;
    assert!(near[0].snippet.text.contains("密碼：>!（已遮蔽）!<"));
    assert_eq!(concealed("程式碼").total, 0);
    assert_eq!(shelf.found("k3y"), ["a.md"]);
    assert_eq!(concealed("k3y").total, 0);
    let code = concealed("port").hits;
    assert!(code[0].snippet.text.contains("key=>!（已遮蔽）!<"));
    let normal = search(&shelf.registry, &SearchQuery::new("admin"), 50);
    assert_eq!(
        normal.hits[0].document.title.as_deref(),
        Some("主機 >!祕密標題!<")
    );
}
