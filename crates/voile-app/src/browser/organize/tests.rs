use std::path::Path;

use super::form::{Listed, MergeForm, resolve_new};

fn listed(name: &str) -> Listed {
    Listed {
        path: Path::new("/lib").join(name),
        relative: name.to_owned(),
        title: name.to_owned(),
    }
}

#[test]
fn new_paths_get_a_markdown_extension() {
    let root = Path::new("/lib");
    assert_eq!(resolve_new(root, "子/新"), root.join("子").join("新.md"));
    assert_eq!(resolve_new(root, "/a.markdown"), root.join("a.markdown"));
}

#[test]
fn merge_order_starts_with_the_source_and_can_be_rearranged() {
    let documents = vec![listed("a.md"), listed("b.md"), listed("c.md")];
    let mut form = MergeForm::new(&documents[1].path.clone(), documents);
    form.add(&Path::new("/lib").join("c.md"));
    form.add(&Path::new("/lib").join("c.md"));
    let names = |form: &MergeForm| -> Vec<String> {
        form.order
            .iter()
            .map(|listed| listed.relative.clone())
            .collect()
    };
    assert_eq!(names(&form), ["b.md", "c.md"]);
    form.shift(1, true);
    assert_eq!(names(&form), ["c.md", "b.md"]);
    form.shift(1, false);
    assert_eq!(names(&form), ["c.md", "b.md"]);
}
