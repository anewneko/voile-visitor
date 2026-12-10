use std::fmt::Write as _;
use std::time::Instant;

use super::Fixture;

const FILES: usize = 5000;
const FOLDERS: usize = 50;

#[test]
#[ignore = "效能量測：cargo test --release -p voile-core library_perf -- --ignored --nocapture"]
fn library_perf_scans_thousands_of_documents() {
    let fixture = Fixture::new("perf");
    for number in 0..FILES {
        let mut text = format!(
            "---\ntags: [標籤{}, 共同]\n---\n# 文件 {number}\n\n",
            number % 20
        );
        for paragraph in 0..20 {
            writeln!(
                text,
                "第 {paragraph} 段：這是一段測試用的中文內容，包含 **強調** 與 [連結](./x.md)。\n"
            )
            .unwrap();
        }
        fixture
            .books
            .write(&format!("folder{}/doc{number}.md", number % FOLDERS), &text);
    }
    let started = Instant::now();
    let mut library = fixture.open();
    let report = library.scan(|_| {}).unwrap();
    let first = started.elapsed();
    assert_eq!(report.added, FILES);
    let started = Instant::now();
    let mut again = fixture.open();
    assert!(again.scan(|_| {}).unwrap().is_empty());
    let second = started.elapsed();
    let started = Instant::now();
    let documents = again.documents().unwrap();
    let listed = started.elapsed();
    assert_eq!(documents.len(), FILES);
    println!("{FILES} 份：第一次掃描 {first:?}，沒有變動時重開 {second:?}，列出全部 {listed:?}");
}
