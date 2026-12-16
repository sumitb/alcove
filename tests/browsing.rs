#[allow(dead_code)]
#[path = "../src/files.rs"]
mod files;
use files::*;
use std::{fs, io};
#[test]
fn grouped_order_and_size_boundaries() -> io::Result<()> {
    let item = |name: &str, size| -> io::Result<Item> {
        let mut row = make_item(
            name.into(),
            name.into(),
            name.to_lowercase(),
            fs::metadata("Cargo.toml")?,
        );
        row.size = size;
        Ok(row)
    };
    let folder = make_item("Z".into(), "Z".into(), "z".into(), fs::metadata("src")?);
    let rows = vec![
        item("A.txt", 1_000_000)?,
        folder,
        item("B.txt", 999_999)?,
        item("C.png", 10_000_000)?,
    ];
    let mut v = View {
        group: Group::Kind,
        column: 2,
        reverse: true,
        ..Default::default()
    };
    let rows = sort_items(rows, &v);
    assert!(rows[0].dir);
    assert_eq!(
        sections(&rows, v.group)
            .iter()
            .map(|s| s.range.len())
            .collect::<Vec<_>>(),
        [1, 1, 2]
    );
    assert_eq!(rows[2].name, "A.txt");
    v.group = Group::Size;
    let rows = sort_items(rows, &v);
    assert_eq!(sections(&rows, v.group).len(), 4);
    assert_eq!(rows[0].size, 999_999);
    assert!(rows[3].dir);
    assert_eq!(sections(&rows, Group::None)[0].range, 0..4);
    Ok(())
}
#[cfg(target_os = "macos")]
#[test]
fn native_tags_preserve_other_colors() -> io::Result<()> {
    let p = std::env::current_dir()?
        .join("target")
        .join(format!("tag-test-{}", std::process::id()));
    fs::File::create_new(&p)?;
    let apply = |name: &str, remove| integration::tag_files(vec![p.clone()], name.into(), remove);
    apply("Custom\n2", false)?;
    apply("Red\n6", false)?;
    let tags = integration::tags(&p)?;
    assert_eq!(tags, ["Custom\n2", "Red\n6"]);
    apply("Red\n6", true)?;
    assert_eq!(integration::tags(&p)?, ["Custom\n2"]);
    apply("Custom\n2", true)?;
    assert!(integration::tags(&p)?.is_empty());
    fs::remove_file(p)
}
#[test]
fn recents_order_and_hidden_items() -> io::Result<()> {
    let base = std::env::current_dir()?
        .join("target")
        .join(format!("recents-{}", std::process::id()));
    fs::create_dir(&base)?;
    for folder in ["A", "B"] {
        fs::create_dir(base.join(folder))?;
    }
    for name in ["first", "second", ".hidden"] {
        fs::write(base.join(name), name)?;
    }
    let view = View {
        recents: true,
        column: 4,
        reverse: true,
        ..Default::default()
    };
    let visits = [
        ("first", 30),
        ("second", 40),
        ("B", 20),
        ("A", 10),
        (".hidden", 50),
    ]
    .map(|(s, t)| (base.join(s), t));
    let rows = integration::recent_items(&base, &view, visits.to_vec())?;
    assert_eq!(
        rows.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["B", "A", "second", "first"]
    );
    let rows = sort_items(
        rows,
        &View {
            recents: true,
            ..Default::default()
        },
    );
    assert_eq!(
        rows.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["A", "B", "first", "second"]
    );
    for name in ["first", "second", ".hidden"] {
        fs::remove_file(base.join(name))?;
    }
    for folder in ["A", "B"] {
        fs::remove_dir(base.join(folder))?;
    }
    fs::remove_dir(base)
}
#[test]
fn browse_and_transfer() -> io::Result<()> {
    let base = std::env::current_dir()?
        .join("target")
        .join(format!("browse-{}", std::process::id()));
    fs::create_dir(&base)?;
    for name in ["Alice", "BoB", ".hidden"] {
        fs::write(base.join(name), name)?;
    }
    let mut v = View::default();
    assert_eq!(list(&base, &v)?.len(), 2);
    v.hidden = true;
    assert_eq!(list(&base, &v)?.len(), 3);
    v.filter = "bob".into();
    assert_eq!(list(&base, &v)?[0].name, "BoB");
    assert!(child(&base, "../test").is_err());
    let sub = base.join("sub");
    fs::create_dir(&sub)?;
    let by_name = View {
        folders: true,
        ..Default::default()
    };
    assert!(!by_name.same_order(&View::default()));
    let rows = list(&base, &by_name)?;
    assert_eq!(rows[0].path, sub);
    let by_size = View {
        column: 2,
        reverse: true,
        ..by_name.clone()
    };
    assert!(!by_size.needs_scan(&by_name));
    assert!(View {
        hidden: true,
        ..by_size.clone()
    }
    .needs_scan(&by_size));
    let rows = sort_items(rows, &by_size);
    assert_eq!(rows[0].name, "Alice");
    assert_eq!(rows.last().unwrap().path, sub);
    let ascending = View {
        reverse: false,
        ..by_size.clone()
    };
    assert!(!ascending.needs_scan(&by_size));
    assert_eq!(sort_items(rows, &ascending)[0].path, sub);
    #[cfg(target_os = "macos")]
    {
        fs::write(base.join("R\u{e9}sum\u{e9} Draft.pdf"), b"test")?;
        v.filter = "  Re\u{301}SUME dr\n".into();
        let hits = list(&base, &v)?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, "PDF");
        v.filter = "\t \n".into();
        assert_eq!(list(&base, &v)?.len(), 5);
    }
    let src = base.join("Alice");
    transfer(&src, &sub, false)?;
    assert!(transfer(&src, &sub, true).is_err());
    assert!(src.exists());
    assert_eq!(fs::read_to_string(sub.join("Alice"))?, "Alice");
    relocate(&src, &base.join("new"))?;
    assert!(!src.exists());
    assert!(transfer(&base, &sub, false).is_err());
    fs::remove_dir_all(base)
}
