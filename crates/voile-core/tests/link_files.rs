use std::fs;
use std::path::PathBuf;

use voile_core::document::Document;
use voile_core::link::{LinkTarget, find_anchor};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("voile-core-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("可建立暫存資料夾");
        Self(path)
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, contents).expect("可寫入");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn file_path(target: LinkTarget) -> PathBuf {
    match target {
        LinkTarget::File { path, .. } => path,
        other => panic!("應為檔案連結：{other:?}"),
    }
}

#[test]
fn literal_percent_file_names_are_found_when_the_decoded_name_is_missing() {
    let dir = TempDir::new("percent");
    let literal = dir.write("100%20done.md", "# 完成\n");
    assert_eq!(
        file_path(LinkTarget::resolve("100%20done.md", &dir.0)),
        literal
    );
    let decoded = dir.write("100 done.md", "# 完成\n");
    assert_eq!(
        file_path(LinkTarget::resolve("100%20done.md", &dir.0)),
        decoded
    );
}

#[test]
fn encoded_chinese_link_opens_the_file_and_finds_the_anchor() {
    let dir = TempDir::new("chinese");
    let target = dir.write("我的 筆記.md", "# 筆記\n\n## 安裝 步驟\n\n內容\n");
    let link = "%E6%88%91%E7%9A%84%20%E7%AD%86%E8%A8%98.md#%E5%AE%89%E8%A3%9D-%E6%AD%A5%E9%A9%9F";
    let LinkTarget::File { path, anchor } = LinkTarget::resolve(link, &dir.0) else {
        panic!("應為檔案連結");
    };
    assert_eq!(path, target);
    let document = Document::open(&path).expect("可開啟");
    assert_eq!(
        find_anchor(&document, anchor.as_deref().expect("有錨點")),
        Some(1)
    );
}
