mod client;

use std::fs;

use client::{Client, TempDir, text};
use serde_json::{Value, json};
use voile_core::library::Registry;

const ORIGINAL: &str = "\u{feff}---\r\ntags: [主機]\r\n---\r\n# 主機\r\n\r\n## 登入\r\n\r\n\
帳號：admin\r\n密碼：>!hun`ter2!<\r\n\r\n舊的說明。\r\n\r\n```ini\r\npass=>!hunter3!<\r\n```\r\n\r\n## 備註\r\n\r\n沒有結尾換行";

fn refusal(result: &Value) -> String {
    assert_eq!(result["isError"], true, "{result}");
    text(result, 0).to_owned()
}

#[test]
fn changes_a_book_with_private_content_over_stdio() {
    let base = TempDir::new("stdio-edit");
    let [config, books] = ["config", "books"].map(|name| base.0.join(name));
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(&books).unwrap();
    let book = books.join("主機.md");
    fs::write(&book, ORIGINAL).unwrap();
    Registry::load(&config).unwrap().add(&books).unwrap();
    let mut client = Client::start(&config);
    let mut said = String::new();

    let read = client.call("read_book", &json!({ "path": "主機.md" }));
    said.push_str(&read.to_string());
    let header: Value = serde_json::from_str(text(&read, 0)).unwrap();
    let version = header["version"].as_str().unwrap().to_owned();
    let mut edit = |client: &mut Client, old: &str, new: &str, version: &str| {
        let arguments = json!({
            "path": "主機.md", "old_text": old, "new_text": new, "version": version
        });
        let answer = client.call("edit_book", &arguments);
        said.push_str(&answer.to_string());
        answer
    };

    let guesses = ["hun`ter2", "hunter3", "letmein"]
        .map(|guess| refusal(&edit(&mut client, guess, "x", &version)));
    assert!(guesses.iter().all(|answer| *answer == guesses[0]));
    for (old, new) in [
        ("!<\n\n舊的", "\n\n舊的"),
        ("\n\n舊的說明", "\n---\n\n舊的說明"),
        ("帳號：admin\n密碼", "# 密碼"),
    ] {
        assert!(refusal(&edit(&mut client, old, new, &version)).contains("防窺"));
    }
    assert_eq!(fs::read_to_string(&book).unwrap(), ORIGINAL);

    let edited = edit(
        &mut client,
        "舊的說明。",
        "新的`說明`。\n第二行。",
        &version,
    );
    assert_ne!(edited["isError"], true, "{edited}");
    let next = &edited["structuredContent"]["version"];
    let inserted = client.call(
        "insert_section",
        &json!({ "path": book, "section": "備註", "text": "加入的一段", "version": next }),
    );
    assert_ne!(inserted["isError"], true, "{inserted}");
    let expected =
        ORIGINAL.replace("舊的說明。", "新的`說明`。\r\n第二行。") + "\r\n\r\n加入的一段";
    assert_eq!(fs::read_to_string(&book).unwrap(), expected);

    let last = inserted["structuredContent"]["version"].as_str().unwrap();
    let saved = expected.replace("加入的一段", "使用者改過");
    fs::write(&book, &saved).unwrap();
    assert!(refusal(&edit(&mut client, "第二行", "x", last)).contains("read_book"));
    assert_eq!(fs::read_to_string(&book).unwrap(), saved);
    assert!(!said.contains("hunter3") && !said.contains("hun`ter2"));
}

#[test]
fn creates_a_book_over_stdio_and_restarting_forgets_versions() {
    let base = TempDir::new("stdio-create");
    let [config, books] = ["config", "books"].map(|name| base.0.join(name));
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(&books).unwrap();
    Registry::load(&config).unwrap().add(&books).unwrap();
    let mut client = Client::start(&config);
    let arguments = json!({
        "library": "books", "relative": "新/書.md", "content": "# 書\n\n密碼：>!pw!<\n\n尾\n"
    });
    let created = client.call("create_book", &arguments);
    assert_eq!(
        created["structuredContent"]["book"]["relative"], "新/書.md",
        "{created}"
    );
    assert!(refusal(&client.call("create_book", &arguments)).contains("已經存在"));
    let read = client.call("read_book", &json!({ "path": "新/書.md" }));
    assert_eq!(text(&read, 1), "# 書\n\n密碼：>!（已遮蔽）!<\n\n尾\n");

    let edit = json!({
        "path": "新/書.md", "old_text": "尾", "new_text": "新",
        "version": created["structuredContent"]["version"]
    });
    let mut restarted = Client::start(&config);
    assert!(refusal(&restarted.call("edit_book", &edit)).contains("read_book"));
    assert_ne!(client.call("edit_book", &edit)["isError"], true);

    let mut read_only = Client::start_with(&config, &["--read-only"]);
    let mut second = arguments.clone();
    second["relative"] = json!("另一份.md");
    assert!(refusal(&read_only.call("create_book", &second)).contains("--read-only"));
    assert!(refusal(&read_only.call("edit_book", &edit)).contains("--read-only"));
    assert!(!books.join("另一份.md").exists());
}
