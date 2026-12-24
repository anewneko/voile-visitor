use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};
use voile_core::library::{Access, Registry};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("voile-mcp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("可建立暫存資料夾");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next_id: u64,
}

impl Client {
    fn start(config: &Path) -> Self {
        Self::start_with(config, &[])
    }

    fn start_with(config: &Path, arguments: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_vwv-mcp"))
            .env("VOILE_CONFIG_DIR", config)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("可啟動 vwv-mcp");
        let input = child.stdin.take().expect("已設定 stdin");
        let output = BufReader::new(child.stdout.take().expect("已設定 stdout"));
        let mut client = Self {
            child,
            input,
            output,
            next_id: 1,
        };
        let info = client.request(
            "initialize",
            &json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "0" }
            }),
        );
        assert_eq!(info["serverInfo"]["name"], "vwv-mcp");
        assert!(
            info["instructions"]
                .as_str()
                .expect("有 instructions")
                .contains("seek")
        );
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        client
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").expect("可寫入 stdin");
        self.input.flush().expect("可寫入 stdin");
    }

    fn request(&mut self, method: &str, params: &Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).expect("可讀取 stdout") > 0,
                "server closed"
            );
            let message: Value = serde_json::from_str(&line).expect("回應是 JSON");
            if message["id"] == id {
                assert!(message.get("error").is_none(), "{message}");
                return message["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: &Value) -> Value {
        self.request(
            "tools/call",
            &json!({ "name": tool, "arguments": arguments }),
        )
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn text(result: &Value, index: usize) -> &str {
    result["content"][index]["text"]
        .as_str()
        .expect("有文字內容")
}

#[test]
fn answers_the_reading_tools_over_stdio() {
    let base = TempDir::new("stdio");
    let config = base.0.join("config");
    let books = base.0.join("books");
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(books.join("子")).unwrap();
    let book = books.join("子").join("魔法.md");
    let content = "---\r\ntags: [魔法, 書庫]\r\n---\r\n# 魔法書\r\n\r\n帕秋莉的魔法。\r\n";
    fs::write(&book, content).unwrap();
    Registry::load(&config).unwrap().add(&books).unwrap();
    let mut client = Client::start(&config);

    let tools = client.request("tools/list", &json!({}));
    let mut names: Vec<&str> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "archive_book",
            "catalog",
            "list_tags",
            "move_book",
            "read_book",
            "seek",
            "tag_book",
            "unarchive_book",
            "untag_book"
        ]
    );

    let found = client.call("seek", &json!({ "query": "帕秋莉" }));
    assert_ne!(found["isError"], true);
    assert!(text(&found, 0).contains("帕秋莉"));
    let hit = &found["structuredContent"]["hits"][0];
    assert_eq!(hit["relative"], "子/魔法.md");
    assert_eq!(hit["title"], "魔法書");
    assert_eq!(hit["section"], json!(["魔法書"]));

    let read = client.call("read_book", &json!({ "path": hit["path"] }));
    let header: Value = serde_json::from_str(text(&read, 0)).unwrap();
    assert_eq!(header["tags"], json!(["魔法", "書庫"]));
    assert_eq!(text(&read, 1), content);

    let listed = client.call("catalog", &json!({}));
    assert_eq!(listed["structuredContent"]["total"], 1);
    assert_eq!(listed["structuredContent"]["libraries"][0]["name"], "books");

    let tags = client.call("list_tags", &json!({}));
    assert_eq!(tags["structuredContent"]["tags"][0]["documents"], 1);

    let missing = client.call("read_book", &json!({ "path": "沒有.md" }));
    assert_eq!(missing["isError"], true);
    assert!(text(&missing, 0).contains("沒有.md"));
}

#[test]
fn tags_books_over_stdio() {
    let base = TempDir::new("stdio-tags");
    let config = base.0.join("config");
    let books = base.0.join("books");
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(&books).unwrap();
    let book = books.join("魔法.md");
    fs::write(&book, "\u{feff}# 魔法書\r\n\r\n帕秋莉。\r\n").unwrap();
    let broken = books.join("壞.md");
    fs::write(&broken, "---\ntitle: [壞\n---\n").unwrap();
    Registry::load(&config).unwrap().add(&books).unwrap();
    let mut client = Client::start(&config);

    let tools = client.request("tools/list", &json!({}));
    let tag_book = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "tag_book")
        .expect("有 tag_book");
    assert_eq!(
        tag_book["inputSchema"]["properties"]["tags"]["type"],
        "array"
    );

    let added = client.call(
        "tag_book",
        &json!({ "path": "魔法.md", "tags": ["魔法", "書庫"] }),
    );
    assert_ne!(added["isError"], true, "{added}");
    let result = &added["structuredContent"];
    assert_eq!(result["written"], true);
    assert_eq!(result["changed"], json!(["魔法", "書庫"]));
    assert_eq!(result["book"]["tags"], json!(["魔法", "書庫"]));
    assert_eq!(
        fs::read_to_string(&book).unwrap(),
        "\u{feff}---\r\ntags: [魔法, 書庫]\r\n---\r\n# 魔法書\r\n\r\n帕秋莉。\r\n"
    );

    let listed = client.call("catalog", &json!({ "tags": ["書庫"] }));
    assert_eq!(listed["structuredContent"]["total"], 1);

    let removed = client.call(
        "untag_book",
        &json!({ "path": book, "tags": ["魔法", "沒有"] }),
    );
    let result = &removed["structuredContent"];
    assert_eq!(result["changed"], json!(["魔法"]));
    assert_eq!(result["unchanged"], json!(["沒有"]));
    assert_eq!(result["book"]["tags"], json!(["書庫"]));

    let refused = client.call("tag_book", &json!({ "path": "壞.md", "tags": ["a"] }));
    assert_eq!(refused["isError"], true);
    assert!(text(&refused, 0).contains("YAML"));
    assert_eq!(
        fs::read_to_string(&broken).unwrap(),
        "---\ntitle: [壞\n---\n"
    );
}

#[test]
fn organizes_books_over_stdio() {
    let base = TempDir::new("stdio-organize");
    let config = base.0.join("config");
    let books = base.0.join("books");
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(&books).unwrap();
    fs::write(books.join("舊.md"), "# 魔法書\n").unwrap();
    let index = books.join("目錄.md");
    fs::write(&index, "[魔法](舊.md)\n").unwrap();
    Registry::load(&config).unwrap().add(&books).unwrap();
    let mut client = Client::start(&config);

    let moved = client.call("move_book", &json!({ "path": "舊.md", "to": "書架/新.md" }));
    assert_ne!(moved["isError"], true, "{moved}");
    assert_eq!(moved["structuredContent"]["book"]["relative"], "書架/新.md");
    assert_eq!(fs::read_to_string(&index).unwrap(), "[魔法](書架/新.md)\n");

    let archived = client.call("archive_book", &json!({ "path": "書架/新.md" }));
    assert_eq!(archived["structuredContent"]["book"]["archived"], true);
    let listed = client.call("catalog", &json!({}));
    assert_eq!(listed["structuredContent"]["total"], 1);

    let restored = client.call("unarchive_book", &json!({ "path": "書架/新.md" }));
    assert_eq!(restored["structuredContent"]["written"], true);
    assert_eq!(
        fs::read_to_string(books.join("書架/新.md")).unwrap(),
        "# 魔法書\n"
    );

    let refused = client.call(
        "move_book",
        &json!({ "path": "目錄.md", "to": "書架/新.md" }),
    );
    assert_eq!(refused["isError"], true);
    assert!(text(&refused, 0).contains("已經存在"));
}

#[test]
fn a_changed_access_applies_to_the_next_call_of_a_running_server() {
    let base = TempDir::new("stdio-access");
    let config = base.0.join("config");
    let books = base.0.join("books");
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(&books).unwrap();
    let book = books.join("書.md");
    fs::write(&book, "內文\n").unwrap();
    let mut gui = Registry::load(&config).unwrap();
    let entry = gui.add(&books).unwrap();
    let mut client = Client::start(&config);
    let tagging = json!({ "path": book, "tags": ["新"] });

    gui.set_access(entry.id(), Access::ReadOnly).unwrap();
    let refused = client.call("tag_book", &tagging);
    assert_eq!(refused["isError"], true);
    assert!(text(&refused, 0).contains("唯讀"));
    assert_eq!(fs::read_to_string(&book).unwrap(), "內文\n");
    let read = client.call("read_book", &json!({ "path": book }));
    assert_eq!(text(&read, 1), "內文\n");

    gui.set_access(entry.id(), Access::Hidden).unwrap();
    let gone = client.call("read_book", &json!({ "path": book }));
    assert!(text(&gone, 0).contains("還沒有新增任何書庫"));

    gui.set_access(entry.id(), Access::Editable).unwrap();
    let added = client.call("tag_book", &tagging);
    assert_eq!(added["structuredContent"]["written"], true, "{added}");
}

#[test]
fn the_arguments_choose_the_folder_and_forbid_writing() {
    let base = TempDir::new("stdio-arguments");
    let [usual, sandbox] = ["usual", "sand box"].map(|name| base.0.join(name));
    let [mine, shared] = ["mine", "shared"].map(|name| base.0.join(name));
    for (config, books) in [(&usual, &mine), (&sandbox, &shared)] {
        fs::create_dir_all(config).unwrap();
        fs::create_dir_all(books).unwrap();
        fs::write(books.join("書.md"), "內文\n").unwrap();
        Registry::load(config).unwrap().add(books).unwrap();
    }
    let folder = sandbox.display().to_string();
    let mut client = Client::start_with(&usual, &["--config-dir", &folder, "--read-only"]);

    let listed = client.call("catalog", &json!({}));
    let libraries = listed["structuredContent"]["libraries"].as_array().unwrap();
    assert_eq!(libraries.len(), 1);
    assert_eq!(libraries[0]["name"], "shared");
    let outside = client.call("read_book", &json!({ "path": mine.join("書.md") }));
    assert!(text(&outside, 0).contains("不在任何書庫內"));
    assert!(!usual.join("libraries").exists());

    let refused = client.call("archive_book", &json!({ "path": "書.md" }));
    assert_eq!(refused["isError"], true);
    assert!(text(&refused, 0).contains("--read-only"));
    assert_eq!(fs::read_to_string(shared.join("書.md")).unwrap(), "內文\n");
}

#[test]
fn bad_arguments_stop_the_server_with_a_reason() {
    let base = TempDir::new("stdio-mistakes");
    let missing = base.0.join("沒有").display().to_string();
    for (arguments, reason) in [
        (vec!["--readonly"], "不認識的參數"),
        (vec!["多餘"], "多餘的參數"),
        (vec!["--config-dir"], "沒有指定資料夾"),
        (vec!["--config-dir", "相對"], "絕對路徑"),
        (vec!["--config-dir", &missing], "無法使用"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_vwv-mcp"))
            .env("VOILE_CONFIG_DIR", &base.0)
            .args(&arguments)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "");
        let explained = String::from_utf8(output.stderr).unwrap();
        assert!(explained.contains(reason), "{explained}");
    }
}
