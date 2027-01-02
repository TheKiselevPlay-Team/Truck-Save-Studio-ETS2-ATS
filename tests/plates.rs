use anyhow::Result;
use truck_save_studio::{config::Game, operation::plates::*};

#[test]
fn catalog_round_trip_for_both_vehicle_types() -> Result<()> {
    for game in [Game::Ets2, Game::Ats] {
        let mut ids = std::collections::HashSet::new();
        for style in catalog(game) {
            let id = style.id;
            assert!(ids.insert(id));
            for trailer in [false, true] {
                let mut p = Plate::with_country(game, id);
                p.text = p.mask(game, trailer).replace('A', "B").replace('0', "4");
                p.region = match id {
                    "russia" => "197",
                    "kazakhstan" => "01",
                    "belarus" => "7",
                    "france" => "2A",
                    _ => "",
                }
                .into();
                let encoded = p.encode(game, trailer, false)?;
                let back = Plate::read(game, trailer, encoded.trim_matches('"'));
                assert_eq!(back.encode(game, trailer, false)?, encoded, "{id} {back:?}");
                assert!(!back.custom);
                assert!(!display(&encoded).contains('<'));
            }
        }
    }
    assert_eq!(USA.len(), 50);
    Ok(())
}

#[test]
fn stock_russian_glyphs_in_free_text_and_old_saves() -> Result<()> {
    let game = Game::Ets2;
    assert!(missing_russian_glyphs(RU_SERIES).is_empty());
    assert_eq!(missing_russian_glyphs("ЖЖА-Ё8D"), "Ж-Ё");
    assert!(!needs_letter_fix("КК|poland"));
    assert!(!needs_letter_fix("K345EK|russia"));
    for trailer in [false, true] {
        for (text, ascii) in [
            ("ТТ018М", "TT018M"),
            ("хХ0011у", "XX0011Y"),
            (RU_SERIES, "ABEKMHOPCTYX"),
        ] {
            let mut p = Plate::free("russia", text);
            for region in ["", "01", "197"] {
                p.region = region.into();
                let encoded = p.encode(game, trailer, false)?;
                assert!(encoded.contains(ascii) && encoded.is_ascii());
                assert!(!needs_letter_fix(&encoded));
                let raw = encoded.trim_matches('"');
                for old in [
                    raw.replace(ascii, &text.to_uppercase()),
                    raw.replace(
                        ascii,
                        &text
                            .to_uppercase()
                            .bytes()
                            .map(|b| {
                                if b.is_ascii() {
                                    char::from(b).to_string()
                                } else {
                                    format!("\\x{b:02x}")
                                }
                            })
                            .collect::<String>(),
                    ),
                ] {
                    assert!(needs_letter_fix(&old));
                    let read = Plate::read(game, trailer, &old);
                    assert_eq!(read.region, region);
                    assert_eq!(read.encode(game, trailer, false)?, encoded);
                    assert_eq!(display(&old), display(&encoded));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn russian_letters_in_custom_text_and_stock_templates() -> Result<()> {
    let game = Game::Ets2;
    assert_eq!(RU_ALPHABET.chars().count(), 33);
    assert_eq!(russian_letters(&normalize(RU_SERIES)), RU_SERIES);
    for trailer in [false, true] {
        for word in [
            "абвгдеёжзийк",
            "лмнопрстуфхц",
            "чшщъыьэюя",
            "ДАЛЬНОБОЙ-77",
            "А123ВС77",
            "ЁЖ 01",
        ] {
            let mut p = Plate::free("russia", word);
            for region in ["", "01", "199"] {
                p.region = region.into();
                let raw = p.encode(game, trailer, false)?;
                let read = Plate::read(game, trailer, raw.trim_matches('"'));
                assert_eq!(read.text, normalize(word));
                assert_eq!(russian_caption(&read.text), word.to_uppercase());
                assert_eq!(read.region, region);
                assert!(display(&raw).contains(&word.to_uppercase()));
                assert_eq!(read.encode(game, trailer, false)?, raw);
            }
        }
        let escaped = r"\xd0\x81\xd0\x96 12|russia";
        assert_eq!(Plate::read(game, trailer, escaped).text, "ЁЖ 12");
        assert_eq!(display(escaped), "ЁЖ 12 · russia");
        for bad in ["АБВГДЕЁЖЗИЙКЛ", "А|Ж", "Т<ret>", "Я\nЖ", r"\x22", "АБВ🙂"]
        {
            assert!(
                Plate::free("russia", bad)
                    .encode(game, trailer, false)
                    .is_err()
            );
        }
        let mut template = Plate::with_country(game, "russia");
        template.text = if trailer { "нх0001" } else { "у123рс" }.into();
        template.region = "77".into();
        let raw = template.encode(game, trailer, false)?;
        assert!(raw.is_ascii());
        assert!(display(&raw).starts_with(&template.text.to_uppercase()));
        assert_eq!(
            normalize(&display(&raw)),
            normalize(&format!("{} 77 · russia", template.text))
        );
        template.text = if trailer { "ёж0001" } else { "ж123рс" }.into();
        assert!(template.encode(game, trailer, false).is_err());
    }
    assert!(
        Plate::free("poland", "ЁЖ")
            .encode(game, false, false)
            .is_err()
    );
    Ok(())
}

#[test]
fn russian_region_round_trip_is_independent_of_number_length() -> Result<()> {
    let game = Game::Ets2;
    for (trailer, text, region) in [
        (false, "A123BC", "01"),
        (true, "AB1234", "197"),
        (false, "TKP", "77"),
        (false, "A 123-BC", "50"),
        (true, "AB-1234", "52"),
        (true, "TEST-2027", "007"),
    ] {
        let mut p = Plate::free("russia", text);
        p.region = region.into();
        let raw = p.encode(game, trailer, false)?;
        assert!(raw.contains(&format!("<sup>{region}</sup>")));
        let mut read = Plate::read(game, trailer, raw.trim_matches('"'));
        assert_eq!(read.text, text);
        assert_eq!(read.region, region);
        assert_eq!(read.encode(game, trailer, false)?, raw);
        read.region = "99".into();
        let updated = read.encode(game, trailer, false)?;
        assert_eq!(updated, raw.replace(&format!(">{region}<"), ">99<"));
    }
    let mut p = Plate::free("russia", "BERLIN");
    assert_eq!(p.encode(game, false, false)?, "\"BERLIN|russia\"");
    for bad in ["7", "12A", "1234", "<ret>"] {
        p.region = bad.into();
        assert!(p.encode(game, false, false).is_err());
    }
    Ok(())
}

#[test]
fn masks_and_region_validation() -> Result<()> {
    let game = Game::Ets2;
    let mut p = Plate::with_country(game, "russia");
    p.text = "а123вс".into();
    p.region = "77".into();
    let raw = p.encode(game, false, false)?;
    assert!(
        raw.contains("A123BC</align>") && raw.ends_with("<sup>77</sup></align></font>|russia\"")
    );
    assert!(p.encode(game, true, false).is_err());
    p.text = "ае 0012".into();
    assert!(p.encode(game, true, false)?.contains("AE0012"));
    for region in ["1", "1X", "1111", "<ret>"] {
        p.region = region.into();
        assert!(p.encode(game, true, false).is_err());
    }
    for (id, text, region, trailer, expected) in [
        ("germany", "B CD 123", "", false, "/lp/germany/b.mat"),
        ("france", "ab123cd", "31", false, "/lp/france/31.mat"),
        ("belarus", "АВ1234", "3", false, "AB 1234-3|belarus"),
        ("belarus", "Х0010К", "7", true, "X 0010 K-7|belarus"),
        ("kazakhstan", "001AAA", "09", false, "001AAA</align>"),
        ("kazakhstan", "05ABC", "10", true, "05 ABC</align>"),
        ("texas", "A012345", "", false, "A01-2345|texas"),
        ("california", "1AB2345", "", true, "1AB2345|california"),
    ] {
        let game = if style(Game::Ats, id).is_some() {
            Game::Ats
        } else {
            Game::Ets2
        };
        let mut p = Plate::with_country(game, id);
        p.text = text.into();
        p.region = region.into();
        let encoded = p.encode(game, trailer, false)?;
        assert!(encoded.contains(expected), "{encoded}");
        let parsed = Plate::read(game, trailer, encoded.trim_matches('"'));
        assert_eq!(parsed.encode(game, trailer, false)?, encoded);
    }
    Ok(())
}
#[test]
fn flags_are_bounded_and_custom_text_cannot_inject_tags() -> Result<()> {
    for &(id, _, _) in FLAGS {
        let mut plate = Plate::free("poland", "ABC 123");
        plate.flag = id.into();
        let text = plate.encode(Game::Ets2, false, false)?;
        assert!(text.contains("/material/ui/white.mat"));
        let copy = Plate::read(Game::Ets2, false, text.trim_matches('"'));
        assert_eq!(copy.flag, id);
        assert!(display(&text).contains("ABC 123"));
        assert_eq!(copy.encode(Game::Ets2, false, false)?, text);
    }
    for bad in [
        "X|foo",
        "<ret>",
        "A\"",
        "AA\nB",
        "too many characters",
        "\\x22",
    ] {
        assert!(
            Plate::free("germany", bad)
                .encode(Game::Ets2, false, false)
                .is_err()
        );
    }
    let mut p = Plate::free("russia", "AB1234");
    p.flag = "germany".into();
    assert!(p.encode(Game::Ets2, true, false).is_err());
    assert!(
        Plate::free("germany", "HELLO")
            .encode(Game::Ats, true, false)
            .is_err()
    );
    assert!(
        Plate::free("california", "ABC")
            .encode(Game::Ets2, true, false)
            .is_err()
    );
    Ok(())
}
