//! Guard the locked versions, including transitive dependencies used by tests and bundled SQLite.

#[test]
fn locked_dependencies_meet_security_floors() {
    let lock: toml::Value = toml::from_str(include_str!("../Cargo.lock")).unwrap();
    let packages = lock["package"].as_array().unwrap();
    for (name, minimum) in [
        ("serde_json", (1, 0, 157)),
        ("rustix", (1, 1, 6)), // RUSTSEC-2026-0486
        ("tokio", (1, 53, 3)), // RUSTSEC-2026-0386
        ("rusqlite", (0, 41, 0)),
        ("libsqlite3-sys", (0, 39, 0)), // RUSTSEC-2026-0459
    ] {
        let mut found = false;
        for package in packages.iter().filter(|p| p["name"].as_str() == Some(name)) {
            found = true;
            let version = package["version"].as_str().unwrap();
            assert!(
                toryo::doctor::parse_semver(version).unwrap() >= minimum,
                "{name} {version} is below {minimum:?}"
            );
        }
        assert!(found, "{name} missing from Cargo.lock");
    }
}

#[test]
fn bundled_sqlite_includes_the_wal_fix() {
    assert!(
        rusqlite::version_number() >= 3_054_000,
        "SQLite {}",
        rusqlite::version()
    );
}
