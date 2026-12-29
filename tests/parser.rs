use truck_save_studio::sii::*;
#[test]
fn roundtrip() -> anyhow::Result<()> {
    for input in [
        include_str!("fixtures/plain_game.sii"),
        include_str!("fixtures/sample_profile.sii"),
    ] {
        let text = format!("\u{feff}{}", input.replace('\n', "\r\n"));
        let doc = parse_sii(text.clone())?;
        assert_eq!(doc.serialize_sii(), text.as_bytes());
    }
    let d = parse_sii(include_str!("fixtures/plain_game.sii").into())?;
    assert_eq!(d.references()[".b"].len(), 1);
    assert!(parse_sii(include_str!("fixtures/damaged.sii").into()).is_err());
    assert!(parse_sii("SiiNunit {\na : .a {\nx: 1\nx: 2\n}\n}".into()).is_err());
    Ok(())
}
