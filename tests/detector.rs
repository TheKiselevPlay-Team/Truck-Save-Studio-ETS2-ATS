use truck_save_studio::{config::*, detector::*};
#[test]
fn profiles_and_formats() -> anyhow::Result<()> {
    let d = tempfile::tempdir()?;
    for g in [Game::Ats, Game::Ets2] {
        let mut c = Config {
            last_game: g,
            ..Default::default()
        };
        let r = d.path().join(g.name());
        c.documents_paths.insert(g, r.clone());
        c.installs.insert(g, d.path().join("install"));
        for n in [
            "profiles",
            "steam_profiles(1.0).bak",
            "steam_profiles(test)",
            "profiles(old)",
            "steam_profiles",
        ] {
            let s = r.join(n).join("D090/save/1");
            std::fs::create_dir_all(&s)?;
            std::fs::write(s.join("game.sii"), b"ScsC")?;
        }
        let list = scan(&c);
        assert_eq!(list.profiles.len(), 5);
        assert!(
            list.profiles
                .iter()
                .all(|p| p.name == "А" && p.slots[0].format == Format::ScsC)
        );
    }
    assert_eq!(Format::detect(b"3nK\x01"), Format::ThreeNk);
    assert_eq!(Format::detect(b"BSII"), Format::Bsii);
    assert_eq!(Format::detect(b"\xef\xbb\xbfSiiNunit"), Format::Text);
    Ok(())
}
