mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::time::Duration;

use common::{FakeSecrets, fakes, host, run_action};
use postil_host::files::{FileRoot, MAX_FILE_BYTES};
use postil_host::testing::install_extension;

#[test]
fn rejects_escape_via_dotdot_absolute_and_symlink() {
    let dir = tempfile::tempdir().unwrap();
    let outside = dir.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.txt"), b"top secret").unwrap();
    let root = FileRoot::new(&dir.path().join("root")).unwrap();
    symlink(&outside, dir.path().join("root/link")).unwrap();

    for bad in [
        "../x",
        "a/../../x",
        "/etc/passwd",
        "a/./b",
        "..",
        "a\\b",
        "a\0b",
    ] {
        assert!(root.read(bad).is_err(), "read accepted {bad:?}");
        assert!(root.write(bad, b"x").is_err(), "write accepted {bad:?}");
    }
    assert!(
        root.read("link/secret.txt").is_err(),
        "symlink escape on read"
    );
    assert!(
        root.write("link/new.txt", b"x").is_err(),
        "symlink escape on write"
    );
    assert!(root.list("link").is_err(), "symlink escape on list");
    assert!(root.rename("link/secret.txt", "stolen.txt").is_err());
    assert!(root.delete("link/secret.txt").is_err());
    assert!(!outside.join("new.txt").exists());
    assert!(outside.join("secret.txt").exists());
}

#[test]
fn write_is_atomic() {
    let dir = tempfile::tempdir().unwrap();
    let root = FileRoot::new(dir.path()).unwrap();
    root.write("n.md", b"old").unwrap();
    // A crash mid-write leaves only a stale temp file: the target stays intact and the temp is hidden.
    fs::write(dir.path().join(".n.md.postil-tmp"), b"half").unwrap();
    assert_eq!(root.read("n.md").unwrap().unwrap(), b"old");
    let names: Vec<_> = root.list("").unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["n.md"]);
    root.write("n.md", b"new").unwrap();
    assert_eq!(root.read("n.md").unwrap().unwrap(), b"new");
    assert!(
        !dir.path().join(".n.md.postil-tmp").exists(),
        "temp file must be renamed away"
    );
}

#[test]
fn roundtrip_list_read_rename_delete() {
    let dir = tempfile::tempdir().unwrap();
    let root = FileRoot::new(dir.path()).unwrap();
    root.write("sub/a.md", "olá".as_bytes()).unwrap();
    root.mkdir("pasta nova").unwrap();
    root.mkdir("pasta nova").unwrap();
    assert!(root.read("missing.md").unwrap().is_none());

    let top: Vec<_> = root
        .list("")
        .unwrap()
        .into_iter()
        .map(|e| (e.name, e.is_dir))
        .collect();
    assert_eq!(
        top,
        [("pasta nova".to_owned(), true), ("sub".to_owned(), true)]
    );

    root.rename("sub/a.md", "pasta nova/b.md").unwrap();
    assert_eq!(
        root.read("pasta nova/b.md").unwrap().unwrap(),
        "olá".as_bytes()
    );
    root.write("c.md", b"x").unwrap();
    assert!(
        root.rename("c.md", "pasta nova/b.md").is_err(),
        "rename must not overwrite"
    );
    assert_eq!(
        root.read("pasta nova/b.md").unwrap().unwrap(),
        "olá".as_bytes()
    );

    assert!(root.delete("pasta nova").is_err(), "non-empty folder");
    root.delete("pasta nova/b.md").unwrap();
    root.delete("pasta nova").unwrap();
    assert!(root.delete("").is_err(), "root cannot be deleted");

    let too_big = vec![0u8; MAX_FILE_BYTES as usize + 1];
    assert!(root.write("big.bin", &too_big).is_err());
    fs::write(dir.path().join("big.bin"), &too_big).unwrap();
    assert!(root.read("big.bin").is_err());
}

#[test]
fn works_through_the_wasm_boundary_and_exposes_the_utc_offset() {
    let dir = tempfile::tempdir().unwrap();
    let files = dir.path().join("files");
    let config = format!(
        "files_dir = \"{}\"\npath = \"nota.md\"\nkey = \"host.utc_offset_secs\"\n",
        files.display()
    );
    let fakes = fakes(FakeSecrets::default());
    run_action(&fakes, &config, "files-write").unwrap();
    assert_eq!(fs::read(files.join("nota.md")).unwrap(), b"stored");
    let card = run_action(&fakes, &config, "config").unwrap();
    let offset: i32 = common::card_text(&card)
        .parse()
        .expect("offset must be an integer");
    assert!(offset.abs() <= 14 * 3600);
}

#[test]
fn denied_without_capability() {
    let dir = tempfile::tempdir().unwrap();
    let ext_dir = install_extension(
        &dir.path().join("extensions"),
        "fixture",
        &format!(
            "files_dir = \"{}\"\npath = \"a\"\n",
            dir.path().join("f").display()
        ),
    );
    fs::write(
        ext_dir.join("manifest.toml"),
        "id = \"fixture\"\ntitle = \"F\"\ndescription = \"d\"\nversion = \"1\"\nsdk = 4\n",
    )
    .unwrap();
    let host = host(
        fakes(FakeSecrets::default()).ports,
        dir.path(),
        Duration::from_secs(5),
    );
    let extension = host.load(&ext_dir).unwrap();
    let mut instance = extension.instantiate().unwrap();
    instance.update(extension.init_event()).unwrap();
    let error = instance
        .update(postil_host::Event::Action("files-read".into()))
        .unwrap_err();
    assert!(error.message().contains("Files"), "{error:?}");
    assert!(
        !dir.path().join("f").exists(),
        "no folder may be created without the capability"
    );
}

#[test]
fn missing_root_config_is_error() {
    let fakes = fakes(FakeSecrets::default());
    let error = run_action(&fakes, "path = \"a\"\n", "files-read").unwrap_err();
    assert!(error.message().contains("files_dir"), "{error:?}");
    let error = run_action(
        &fakes,
        "files_dir = \"relative/dir\"\npath = \"a\"\n",
        "files-read",
    )
    .unwrap_err();
    assert!(error.message().contains("absolute"), "{error:?}");
}

#[test]
fn write_never_follows_a_planted_temp_symlink() {
    let dir = tempfile::tempdir().unwrap();
    let outside = dir.path().join("outside.txt");
    fs::write(&outside, b"untouched").unwrap();
    let root = FileRoot::new(&dir.path().join("root")).unwrap();
    symlink(&outside, dir.path().join("root/.t.md.postil-tmp")).unwrap();
    root.write("t.md", b"mine").unwrap();
    assert_eq!(fs::read(&outside).unwrap(), b"untouched");
    assert_eq!(root.read("t.md").unwrap().unwrap(), b"mine");
}

#[test]
fn failed_write_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = FileRoot::new(dir.path()).unwrap();
    root.mkdir("dd").unwrap();
    assert!(root.write("dd", b"x").is_err());
    assert!(!dir.path().join(".dd.postil-tmp").exists());
}
