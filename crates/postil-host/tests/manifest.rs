mod common;

use std::fs;
use std::time::Duration;

use common::{FakeSecrets, fakes, host};
use postil_host::testing::{install_extension, install_extension_as};

mod manifest {
    use super::*;

    #[test]
    fn rejects_sdk_3_and_lists_incompatible() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("extensions");
        install_extension(&root, "fixture", "");
        let old = install_extension_as(&root, "fixture", "old-ext", "");
        fs::write(
            old.join("manifest.toml"),
            "id = \"old-ext\"\ntitle = \"Old\"\nsdk = 3\n",
        )
        .unwrap();

        let host = host(
            fakes(FakeSecrets::default()).ports,
            &dir.path().join("data"),
            Duration::from_secs(5),
        );
        let results = host.scan(&root).unwrap();

        let errors: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].id, "old-ext");
        assert!(
            errors[0]
                .message
                .contains("unsupported sdk 3 (host speaks 4)"),
            "{}",
            errors[0].message
        );
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    }

    #[test]
    fn accepts_sdk_4_with_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let ext_dir = install_extension(&dir.path().join("extensions"), "fixture", "");
        let host = host(
            fakes(FakeSecrets::default()).ports,
            dir.path(),
            Duration::from_secs(5),
        );
        let extension = host.load(&ext_dir).unwrap();
        assert_eq!(extension.manifest.version, "0.1.0");
        assert!(!extension.manifest.description.is_empty());
        assert_eq!(extension.manifest.icon, "puzzle");
    }
}
