use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

pub(in crate::browser::tests) struct Files {
    root: PathBuf,
}

impl Files {
    pub(in crate::browser::tests) fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "voile-wp4-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("可建立暫存資料夾");
        Self { root }
    }

    pub(in crate::browser::tests) fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("有上層資料夾")).expect("可建立資料夾");
        fs::write(&path, contents).expect("可寫入");
        path
    }

    pub(in crate::browser::tests) fn path(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.root.clone(), |path, part| path.join(part))
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub(in crate::browser::tests) fn long_document(title: &str, headings: &[&str]) -> String {
    let mut source = format!("# {title}\n\n");
    for heading in headings {
        for index in 0..25 {
            writeln!(source, "第 {index} 段：為了讓頁面夠長，這裡放一些文字。\n").unwrap();
        }
        writeln!(source, "## {heading}\n").unwrap();
    }
    for index in 0..25 {
        writeln!(source, "後記 {index}：讓最後的標題也能捲到頂端。\n").unwrap();
    }
    source.push_str("結尾段落。\n");
    source
}
