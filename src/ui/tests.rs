use super::*;
#[path = "../../tests/support/roads.rs"]
mod roads;

#[test]
fn map_resolves_names_and_preserves_local_overrides() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut c = Config::default();
    c.documents_paths
        .insert(Game::Ets2, tmp.path().join("demo"));
    c.installs.insert(Game::Ets2, tmp.path().join("install"));
    let mut app = Studio::new(c, tmp.path().into(), &ctx);
    settle(&mut app, &ctx)?;
    app.scan.places.cities.insert(
        "demo".into(),
        truck_save_studio::places::City {
            source: "demo.scs".into(),
            original: "Amagasaki".into(),
            country: "japan".into(),
            key: "demo".into(),
        },
    );
    app.c.language = "ru".into();
    for (id, name, region) in [
        ("aerotb", "Aéroport Toulouse-Blagnac", "france"),
        ("uralsk", "Uralsk", "kazakhstan"),
        ("trial_001", "Demo Town", "fictional"),
        ("mixed", "Шалkар", "kazakhstan"),
    ] {
        app.scan.places.cities.insert(
            id.into(),
            truck_save_studio::places::City {
                source: "demo.scs".into(),
                original: name.into(),
                country: region.into(),
                key: id.into(),
            },
        );
    }
    assert_eq!(
        app.display_city("aerotb"),
        ("Аэропорт Тулуза-Бланьяк".to_string(), false)
    );
    assert_eq!(app.display_city("uralsk"), ("Уральск".to_string(), false));
    assert_eq!(
        app.display_city("chepeck"),
        ("Кирово-Чепецк".to_string(), false)
    );
    assert_eq!(app.city_country(&app.tr(), "chepeck"), "Россия");
    assert_eq!(app.city_name("mixed"), "Шалкар");
    let (approximate, inferred) = app.display_city("trial_001");
    assert!(inferred && !approximate.contains('≈'));
    app.c
        .translations
        .insert("ETS2|demo.scs|trial_001".into(), "Пробный город".into());
    assert_eq!(
        app.display_city("trial_001"),
        ("Пробный город".to_string(), false)
    );
    assert_eq!(app.city_name("demo"), "Амагасаки");
    assert_eq!(app.city_country(&app.tr(), "antalya"), "Турция");
    assert_eq!(app.city_name("moscow_pr"), "Москва");
    assert_eq!(app.city_country(&app.tr(), "baku_rtc"), "Азербайджан");
    assert_eq!(
        app.city_country(&app.tr(), "adelaide"),
        app.tr()("notfound")
    );
    app.c
        .translations
        .insert(app.country_key("adelaide"), "AU".into());
    assert_eq!(app.city_country(&app.tr(), "adelaide"), "Австралия");
    app.c
        .translations
        .insert("ETS2|demo.scs|demo".into(), "Мой город".into());
    assert_eq!(app.city_name("demo"), "Мой город");
    app.c.language = "en".into();
    assert_eq!(app.display_city("uralsk"), ("Uralsk".to_string(), false));
    assert_eq!(app.city_name("chepeck"), "Kirovo-Chepetsk");
    assert_eq!(app.city_country(&app.tr(), "chepeck"), "Russia");
    assert_eq!(app.city_name("demo"), "Amagasaki");
    assert_eq!(app.city_country(&app.tr(), "adelaide"), "Australia");
    assert_eq!(app.city_name("antalya"), "Antalya");
    Ok(())
}

fn settle(app: &mut Studio, ctx: &Context) -> Result<()> {
    for _tick in 0..1000 {
        app.poll(ctx);
        app.handle_files(ctx);
        if app.rx.is_none() {
            ensure!(app.error.is_empty(), "{}", app.error);
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    anyhow::bail!("UI timeout")
}

fn press(app: &mut Studio, ctx: &Context, key: &str) -> Result<()> {
    let caption = app.tr()(key);
    press_caption(app, ctx, caption)
}
fn press_caption(app: &mut Studio, ctx: &Context, caption: &str) -> Result<()> {
    press_label(app, ctx, caption, false)
}
fn ui_frame(app: &mut Studio, ctx: &Context, events: Vec<Event>) -> FullOutput {
    ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1150., 900.))),
            events,
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().show(ctx, |ui| app.body(ui));
        },
    )
}
fn press_label(app: &mut Studio, ctx: &Context, caption: &str, popup: bool) -> Result<()> {
    let mut frame = |events| ui_frame(app, ctx, events);
    let output = frame(vec![]);
    let mut matches = output.shapes.iter().filter_map(|s| match &s.shape {
        Shape::Text(v) if v.galley.text() == caption => Some(v.visual_bounding_rect().center()),
        _ => None,
    });
    let pos = if popup {
        matches.next_back()
    } else {
        matches.next()
    }
    .ok_or_else(|| anyhow::anyhow!("Button {caption}"))?;
    for pressed in [true, false] {
        frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    settle(app, ctx)
}

fn type_in(app: &mut Studio, ctx: &Context, hint: &str, text: &str) -> Result<()> {
    press(app, ctx, hint)?;
    ui_frame(app, ctx, vec![Event::Text(text.into())]);
    Ok(())
}

#[test]
fn recipient_dropdowns_select_profile_and_slot_in_both_fleets() -> Result<()> {
    for page in [1, 2] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = tuning_studio(tmp.path(), &ctx)?;
        app.i.page = page;
        app.i.tuning.tuning_only = page == 2;
        app.choose_target((Some(0), Some(0)));
        let p = &mut app.scan.profiles[2];
        p.name = "Север".into();
        p.cloud = true;
        p.slots.push(detector::Slot {
            path: p.path.join("save/quicksave"),
            date: "2026-12-31".into(),
            format: p.slots[0].format,
            files: vec![],
        });
        let first = app.scan.profiles[0].name.clone();
        press_caption(&mut app, &ctx, &first)?;
        press_label(&mut app, &ctx, "Север · Steam Cloud", true)?;
        assert_eq!((app.i.p, app.i.slot), (Some(2), None));
        let pick_slot = app.tr()("pickSlot");
        press_label(&mut app, &ctx, pick_slot, true)?;
        press_label(&mut app, &ctx, "quicksave   ·   2026-12-31", true)?;
        assert_eq!((app.i.p, app.i.slot), (Some(2), Some(1)));
        assert!(app.save.is_none());
    }
    Ok(())
}

#[test]
fn transfer_between_profiles_trailer_recipient_switch() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = tuning_studio(tmp.path(), &ctx)?;
    app.i.page = 2;
    let path = |i: usize| app.scan.profiles[i].slots[0].path.join("game.sii");
    let [first, donor, second] = [0, 1, 2].map(path);
    let original = std::fs::read(&first)?;
    let src = std::fs::read(&donor)?;
    let title = |i: usize| format!("box · {} · test · .tr", leaf(&app.scan.profiles[i].path));
    let [a, b, c] = [0, 1, 2].map(title);
    app.choose_target((Some(0), Some(0)));
    press(&mut app, &ctx, "tLoadTarget")?;
    let profile = app.scan.profiles[1].name.clone();
    let slot = format!("1   ·   {}", app.scan.profiles[1].slots[0].date);
    press(&mut app, &ctx, "pickProfile")?;
    press_label(&mut app, &ctx, &profile, true)?;
    press(&mut app, &ctx, "pickSlot")?;
    press_label(&mut app, &ctx, &slot, true)?;
    press(&mut app, &ctx, "tLoad")?;
    press_caption(&mut app, &ctx, &b)?;
    press_caption(&mut app, &ctx, &a)?;
    press(&mut app, &ctx, "tAll")?;
    app.choose_target((Some(2), Some(0)));
    press(&mut app, &ctx, "tLoadTarget")?;
    press_caption(&mut app, &ctx, &c)?;
    press(&mut app, &ctx, "tPreview")?;
    assert!(app.pending.is_none());
    press(&mut app, &ctx, "tAll")?;
    press(&mut app, &ctx, "tPreview")?;
    let Some(Pending::Edit(plan)) = app.pending.take() else {
        anyhow::bail!("trailer preview")
    };
    assert_eq!(plan.path, second);
    assert_eq!(plan.tuning_source.as_ref().unwrap().0, donor);
    app.confirm(&ctx, Pending::Edit(plan));
    settle(&mut app, &ctx)?;
    assert_eq!(std::fs::read(first)?, original);
    assert_eq!(std::fs::read(donor)?, src);
    assert!(std::fs::read_to_string(second)?.contains(&format!(
        "/paint_job/{}.sii",
        leaf(&app.scan.profiles[1].path)
    )));
    assert_eq!(app.i.page, 2);
    Ok(())
}

fn tuning_studio(tmp: &Path, ctx: &Context) -> Result<Studio> {
    let root = tmp.join("game");
    for name in ["AA", "BB", "CC"] {
        let slot = root.join("profiles").join(name).join("save/1");
        std::fs::create_dir_all(&slot)?;
        std::fs::write(
            slot.join("game.sii"),
            include_str!("../../tests/fixtures/sample_truck_game.sii")
                .replace("/engine/a.", &format!("/engine/{name}."))
                .replace("trailer : .tr {",&format!("vehicle_paint_job_accessory : .paint {{\n data_path: \"/def/vehicle/trailer_owned/box/paint_job/{name}.sii\"\n}}\ntrailer : .tr {{\n accessories: 1\n accessories[0]: .paint\n license_plate: \"{name}|test\""))
                .replace("ABC", name),
        )?;
        std::fs::write(
            slot.join("info.sii"),
            "SiiNunit\n{\nsave_container : .info {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
        )?;
    }
    let mut c = Config::default();
    c.documents_paths.insert(Game::Ets2, root);
    c.installs.insert(Game::Ets2, tmp.join("install"));
    let mut app = Studio::new(c, tmp.into(), ctx);
    settle(&mut app, ctx)?;
    app.c.language = "ru".into();
    app.i.tuning.tuning_only = true;
    Ok(app)
}
fn select_fleet_profile(app: &mut Studio, ctx: &Context, n: usize) -> Result<()> {
    let p = &app.scan.profiles[n];
    let name = p.name.clone();
    let slot = format!("1   ·   {}", p.slots[0].date);
    press(app, ctx, "pickProfile")?;
    press_label(app, ctx, &name, true)?;
    press(app, ctx, "pickSlot")?;
    press_label(app, ctx, &slot, true)
}

#[test]
fn garage_search_follows_donor_selection_in_both_fleets() -> Result<()> {
    for page in [1, 2] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        theme::apply(&ctx, page == 1, page == 2);
        let mut app = tuning_studio(tmp.path(), &ctx)?;
        app.i.page = page;
        let file = app.scan.profiles[0].slots[0].path.join("game.sii");
        let original = include_bytes!("../../tests/fixtures/empty_garage.sii");
        std::fs::write(&file, original)?;
        let name = leaf(&app.scan.profiles[1].path);
        let vehicle = if page == 1 {
            format!("demo · {name} · germany · Текущий · .a")
        } else {
            format!("box · {name} · test · .tr")
        };
        let visible = |app: &mut Studio, key: &str| {
            let label = app.tr()(key);
            ui_frame(app, &ctx, vec![])
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(text) if text.galley.text() == label => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
        };
        press(&mut app, &ctx, "pMode")?;
        assert!(visible(&mut app, "pCity").is_none());
        select_fleet_profile(&mut app, &ctx, 1)?;
        press(&mut app, &ctx, "tLoad")?;
        select_fleet_profile(&mut app, &ctx, 0)?;
        press(&mut app, &ctx, "tLoadTarget")?;
        assert!(visible(&mut app, "pCity").is_none());
        press_caption(&mut app, &ctx, &vehicle)?;
        let source = visible(&mut app, "search").unwrap();
        let city = visible(&mut app, "pCity").unwrap();
        assert!(
            city.x > source.x && (city.y - source.y).abs() < 3.,
            "{source:?} {city:?}"
        );
        let output = ui_frame(&mut app, &ctx, vec![]);
        assert!(!output.shapes.iter().any(|s| matches!(&s.shape,
            Shape::Text(text) if text.galley.text() == "Поиск по профилю, слоту или дате"
        )));
        type_in(&mut app, &ctx, "pCity", "berl")?;
        let mut garage = app.garage_name("garage.berlin");
        if page == 1 {
            garage.push_str(" · Место 2");
        }
        press_caption(&mut app, &ctx, &garage)?;
        assert!(visible(&mut app, "pPreview").is_some());
        press_caption(&mut app, &ctx, &vehicle)?;
        assert!(visible(&mut app, "pCity").is_none());
        assert!(visible(&mut app, "pPreview").is_none());
        press_caption(&mut app, &ctx, &vehicle)?;
        assert!(visible(&mut app, "pCity").is_some());
        assert!(visible(&mut app, "pPreview").is_none());
        press_caption(&mut app, &ctx, &garage)?;
        assert!(visible(&mut app, "pPreview").is_some());
        type_in(&mut app, &ctx, "pCity", "no_match")?;
        assert!(visible(&mut app, "searchEmpty").is_some());
        assert!(visible(&mut app, "pPreview").is_none());
        press(&mut app, &ctx, "tClose")?;
        assert!(visible(&mut app, "pCity").is_none());
        assert!(visible(&mut app, "searchEmpty").is_none());
        assert_eq!(std::fs::read(file)?, original);
    }
    Ok(())
}

#[test]
fn add_to_garage_from_empty_fleet_and_open_the_new_truck() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = tuning_studio(tmp.path(), &ctx)?;
    app.i.page = 1;
    let file = app.scan.profiles[0].slots[0].path.join("game.sii");
    let original = include_bytes!("../../tests/fixtures/empty_garage.sii");
    std::fs::write(&file, original)?;
    let name = leaf(&app.scan.profiles[1].path);
    press(&mut app, &ctx, "pMode")?;
    select_fleet_profile(&mut app, &ctx, 1)?;
    press(&mut app, &ctx, "tLoad")?;
    press_caption(
        &mut app,
        &ctx,
        &format!("demo · {name} · germany · Текущий · .a"),
    )?;
    select_fleet_profile(&mut app, &ctx, 0)?;
    press(&mut app, &ctx, "tLoadTarget")?;
    let garage = app.garage_name("garage.berlin");
    type_in(&mut app, &ctx, "pCity", "БЕРЛ")?;
    press_label(&mut app, &ctx, &format!("{garage} · Место 2"), true)?;
    press(&mut app, &ctx, "pPreview")?;
    let plan = app
        .pending
        .take()
        .ok_or_else(|| anyhow::anyhow!("no preview"))?;
    assert_eq!(std::fs::read(file)?, original);
    app.confirm(&ctx, plan);
    settle(&mut app, &ctx)?;
    let save = app.save.as_ref().unwrap();
    assert_eq!(save.vehicles.len(), 1);
    assert_eq!(save.vehicles[0].garage, "garage.berlin");
    assert_eq!(app.i.selected, save.vehicles[0].id);
    assert_eq!(app.i.original.money, Some(123456));
    assert_eq!(app.backups.len(), 1);
    Ok(())
}
#[test]
fn truck_region_visible_in_scrolled_service_page() -> Result<()> {
    for size in [vec2(1250., 805.), vec2(1250., 670.), vec2(760., 445.)] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = tuning_studio(tmp.path(), &ctx)?;
        theme::apply(&ctx, true, false);
        app.i.page = 1;
        let profile = &app.scan.profiles[0];
        let file = profile.slots[0].path.join("game.sii");
        let data = std::fs::read_to_string(&file)?
            .replace(
                " odometer: 123",
                " odometer: 123\n integrity_odometer: 100\n trip_distance_km: 17",
            )
            .replace(
                &format!("{}|germany", leaf(&profile.path)),
                "<font xscale=0.8 yscale=0.8><align right=96>A123BC</align>\
                 <ret><align left=104><sup>197</sup></align></font>|russia",
            );
        std::fs::write(&file, data)?;
        app.choose_target((Some(0), Some(0)));
        app.i.service = Some("license_plate");
        app.load_target(&ctx);
        settle(&mut app, &ctx)?;
        let mut frame = |events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default()
                        .frame(Frame::new().inner_margin(22))
                        .show(ctx, |ui| {
                            ScrollArea::vertical()
                                .id_salt(app.i.page)
                                .auto_shrink([false, false])
                                .show_list(ui, |ui| app.body(ui));
                        });
                },
            )
        };
        for _ in 0..25 {
            frame(vec![]);
        }
        let out = frame(vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t)
                    if t.galley.text() == "197"
                        && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
                {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("region clipped at {size:?}"));
        for pressed in [true, false] {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        frame(vec![
            Event::Key {
                key: Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            },
            Event::Text("05".into()),
        ]);
        assert_eq!(app.i.plate.region, "05");
        assert_eq!(app.i.plate.text, "А123ВС");
    }
    Ok(())
}

#[test]
fn russian_plate_region_is_editable_below_the_flag_in_both_fleets() -> Result<()> {
    for (page, hint, input, region) in [
        (1, "А123ВС", "а123вс", "01"),
        (2, "АВ1234", "ав1234", "777"),
    ] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        theme::apply(&ctx, page == 1, page == 2);
        let mut app = tuning_studio(tmp.path(), &ctx)?;
        app.i.page = page;
        app.c.language = if page == 1 { "ru" } else { "en" }.into();
        press(&mut app, &ctx, "license_plate")?;
        select_fleet_profile(&mut app, &ctx, 0)?;
        press(&mut app, &ctx, "serviceLoad")?;
        ui_frame(&mut app, &ctx, vec![]);
        let (current, russia) = if page == 1 {
            ("DE · Германия", "RU · Россия")
        } else {
            ("test", "RU · Russia")
        };
        press_caption(&mut app, &ctx, current)?;
        press_label(&mut app, &ctx, russia, true)?;
        assert_eq!(app.i.plate.country, "russia");
        let out = ui_frame(&mut app, &ctx, vec![]);
        let red = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == Color32::from_rgb(0xd5, 0x2b, 0x1e) => Some(r.rect),
                _ => None,
            })
            .expect("red stripe");
        let field = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "77" => Some(t.visual_bounding_rect()),
                _ => None,
            })
            .expect("region field");
        assert!(
            red.bottom() < field.top() && (red.center().x - field.center().x).abs() < 3.,
            "{red:?} {field:?}"
        );
        press_caption(&mut app, &ctx, hint)?;
        ui_frame(&mut app, &ctx, vec![Event::Text(input.into())]);
        assert_eq!(app.i.plate.text, hint);
        press_caption(&mut app, &ctx, "77")?;
        ui_frame(&mut app, &ctx, vec![Event::Text(region.into())]);
        assert_eq!(app.i.plate.region, region);
        assert_eq!(app.i.plate.text, hint);
        press(&mut app, &ctx, "lpSave")?;
        let plan = app.pending.take().expect("registration preview");
        app.confirm(&ctx, plan);
        settle(&mut app, &ctx)?;
        assert_eq!(app.i.plate.text, hint);
        assert_eq!(app.i.plate.region, region);
        assert_eq!(app.backups.len(), 1);
        app.show_report = false;
        press(&mut app, &ctx, "lpCustom")?;
        press_caption(&mut app, &ctx, region)?;
        ui_frame(
            &mut app,
            &ctx,
            vec![
                Event::Key {
                    key: Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::COMMAND,
                },
                Event::Text("50".into()),
            ],
        );
        assert_eq!(app.i.plate.region, "50");
        press(&mut app, &ctx, "lpSave")?;
        let plan = app.pending.take().expect("region-only change");
        app.confirm(&ctx, plan);
        settle(&mut app, &ctx)?;
        assert_eq!(app.i.plate.text, hint);
        assert_eq!(app.i.plate.region, "50");
        assert_eq!(app.backups.len(), 2);
    }
    Ok(())
}

#[test]
fn resave_russian_custom_plates_without_retyping() -> Result<()> {
    for (page, kind, ru, ascii) in [
        (1, "vehicle : .a", "РР0123Т", "PP0123T"),
        (2, "trailer : .tr", "ТТ018М", "TT018M"),
    ] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = tuning_studio(tmp.path(), &ctx)?;
        let path = app.scan.profiles[0].slots[0].path.join("game.sii");
        let data = std::fs::read_to_string(&path)?;
        let start = data.find(kind).unwrap();
        let field = start + data[start..].find(" license_plate: ").unwrap();
        let end = field + data[field..].find('\n').unwrap();
        let old = format!(
            "{} license_plate: \"<font xscale=0.8 yscale=0.8><align right=96>{ru}</align><ret><align left=104><sup>01</sup></align></font>|russia\"{}",
            &data[..field],
            &data[end..]
        );
        std::fs::write(&path, &old)?;
        app.i.page = page;
        app.choose_target((Some(0), Some(0)));
        app.i.service = Some("license_plate");
        app.load_target(&ctx);
        settle(&mut app, &ctx)?;
        ui_frame(&mut app, &ctx, vec![]);
        assert_eq!(app.i.plate.text, ru);
        press(&mut app, &ctx, "lpSave")?;
        let plan = app.pending.take().expect("letter repair preview");
        let Pending::Edit(edit) = &plan else {
            panic!("expected edit")
        };
        assert!(edit.warnings.iter().any(|s| s == "lpRuEncoding"));
        app.confirm(&ctx, plan);
        settle(&mut app, &ctx)?;
        assert_eq!(std::fs::read_to_string(&path)?, old.replace(ru, ascii));
        assert_eq!(app.i.plate.text, ru);
        assert_eq!(app.i.plate.region, "01");
        assert_eq!(app.backups.len(), 1);
    }
    Ok(())
}

#[test]
fn typing_cyrillic_directly_on_the_plate_keeps_focus_and_region() -> Result<()> {
    for page in [1, 2] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = tuning_studio(tmp.path(), &ctx)?;
        app.i.page = page;
        app.choose_target((Some(0), Some(0)));
        app.i.service = Some("license_plate");
        app.load_target(&ctx);
        settle(&mut app, &ctx)?;
        ui_frame(&mut app, &ctx, vec![]);
        app.i.plate =
            truck_save_studio::operation::plates::Plate::with_country(Game::Ets2, "russia");
        app.i.plate.region = "01".into();
        let old = if page == 1 { "В321КА" } else { "КА4321" };
        app.i.plate.text = old.into();
        press_caption(&mut app, &ctx, old)?;
        ui_frame(
            &mut app,
            &ctx,
            vec![Event::Key {
                key: Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }],
        );
        assert!(!app.i.plate.custom);
        for letter in "ёжик-5".chars() {
            ui_frame(&mut app, &ctx, vec![Event::Text(letter.to_string())]);
        }
        assert!(app.i.plate.custom);
        assert_eq!(app.i.plate.text, "ЁЖИК-5");
        press(&mut app, &ctx, "lpSave")?;
        let plan = app.pending.take().expect("Cyrillic plate preview");
        app.confirm(&ctx, plan);
        settle(&mut app, &ctx)?;
        assert_eq!(app.i.plate.text, "ЁЖИК-5");
        assert_eq!(app.i.plate.region, "01");
        assert!(app.i.plate.custom);
        app.i.search = "ёжик".into();
        ui_frame(&mut app, &ctx, vec![]);
        assert!(!app.i.selected.is_empty());
    }
    Ok(())
}

#[test]
fn sync_existing_truck_mileage_without_changing_the_odometer() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = tuning_studio(tmp.path(), &ctx)?;
    app.i.page = 1;
    let path = app.scan.profiles[0].slots[0].path.join("game.sii");
    let text = std::fs::read_to_string(&path)?
        .replace("odometer: 123", "odometer: 40000")
        .replace(" assigned_truck:", " truck_profit_logs: 2\n truck_profit_logs[0]: .log\n truck_profit_logs[1]: .other_log\n assigned_truck:")
        .replace("bank : .b {", "profit_log : .log {\n stats_data: 0\n acc_distance_free: 0\n acc_distance_on_job: 0\n}\nprofit_log : .other_log {\n stats_data: 0\n acc_distance_free: 55\n acc_distance_on_job: 0\n}\nbank : .b {");
    std::fs::write(&path, &text)?;
    press(&mut app, &ctx, "odometer")?;
    select_fleet_profile(&mut app, &ctx, 0)?;
    press(&mut app, &ctx, "serviceLoad")?;
    ui_frame(&mut app, &ctx, vec![]);
    assert_eq!(app.i.km, 40000);
    assert_eq!(app.i.garage_km, Some((0, 0)));
    assert!(app.i.sync_mileage);
    press(&mut app, &ctx, "mileage")?;
    let plan = app.pending.take().expect("Log-only preview");
    let Pending::Edit(edit) = &plan else {
        panic!("expected mileage edit")
    };
    assert_eq!(edit.changes.len(), 1);
    assert_eq!(edit.changes[0].field, "acc_distance_free");
    app.confirm(&ctx, plan);
    settle(&mut app, &ctx)?;
    assert_eq!(app.i.garage_km, Some((40000, 0)));
    assert_eq!(
        std::fs::read_to_string(path)?,
        text.replace("acc_distance_free: 0", "acc_distance_free: 40000")
    );
    assert_eq!(app.backups.len(), 1);
    Ok(())
}

#[test]
fn delivered_weight_accepts_both_decimal_separators() {
    for text in ["14320.75", "14320,75", " 14320,750 "] {
        assert_eq!(service::parse_weight(text), Some(14320.75));
    }
    for text in ["", "-1", "1.2,3", "NaN", "1e9", "999999999", "1 kg"] {
        assert_eq!(service::parse_weight(text), None);
    }
}

#[test]
fn vehicle_service_tabs_save_to_the_selected_vehicle() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = tuning_studio(tmp.path(), &ctx)?;
    app.i.page = 1;
    let path = app.scan.profiles[0].slots[0].path.join("game.sii");
    let text=std::fs::read_to_string(&path)?
        .replace(" trailers[0]: .tr", " trailers[0]: .tr\n trailer_utilization_logs: 1\n trailer_utilization_logs[0]: .tr_log")
        .replace("trailer : .tr {","trailer_utilization_log : .tr_log {\n entries: 0\n total_driven_distance_km: 347\n total_transported_cargoes: 7\n total_transported_weight: 52700\n}\ntrailer : .tr {\n odometer: 42\n integrity_odometer: 100\n trailer_body_wear_unfixable: 0.5");
    std::fs::write(&path, text)?;
    let apply = |app: &mut Studio| -> Result<()> {
        let pending = app
            .pending
            .take()
            .ok_or_else(|| anyhow::anyhow!("Missing plan"))?;
        app.confirm(&ctx, pending);
        settle(app, &ctx)?;
        app.show_report = false;
        Ok(())
    };
    press(&mut app, &ctx, "refuel")?;
    select_fleet_profile(&mut app, &ctx, 0)?;
    press(&mut app, &ctx, "serviceLoad")?;
    let fill = format!("{} · 100 % × 1", app.tr()("fuel"));
    press_caption(&mut app, &ctx, &fill)?;
    apply(&mut app)?;
    assert_eq!(app.i.page, 1);
    assert_eq!(app.i.service, Some("refuel"));
    assert!(std::fs::read_to_string(&path)?.contains("fuel_relative: 1"));
    app.i.page = 2;
    app.i.service = None;
    assert!(press(&mut app, &ctx, "refuel").is_err());
    press(&mut app, &ctx, "repair")?;
    press(&mut app, &ctx, "restoreWear")?;
    press_caption(&mut app, &ctx, "Отремонтировать · 1")?;
    apply(&mut app)?;
    assert_eq!(app.i.selected, ".tr");
    let text = std::fs::read_to_string(&path)?;
    assert!(
        text.contains("trailer_body_wear_unfixable: 0\n")
            && text.contains("engine_wear_unfixable: 0.15")
    );
    assert!(press(&mut app, &ctx, "odometer").is_err());
    press(&mut app, &ctx, "trailerStats")?;
    assert_eq!(app.i.km, 347);
    assert_eq!(app.i.cargoes, "7");
    assert_eq!(app.i.delivered_kg, "52700");
    let replace_field = |app: &mut Studio, value: &str, new: &str| -> Result<()> {
        press_caption(app, &ctx, value)?;
        ui_frame(
            app,
            &ctx,
            vec![
                Event::Key {
                    key: Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::COMMAND,
                },
                Event::Text(new.into()),
            ],
        );
        Ok(())
    };
    replace_field(&mut app, "7", "139")?;
    replace_field(&mut app, "52700", "-12")?;
    press(&mut app, &ctx, "saveTrailerStats")?;
    assert!(app.pending.is_none());
    replace_field(&mut app, "-12", "80850,5")?;
    app.i.km = 5000;
    press(&mut app, &ctx, "saveTrailerStats")?;
    let Some(Pending::Edit(plan)) = &app.pending else {
        panic!("missing statistics preview")
    };
    assert_eq!(plan.changes.len(), 3);
    assert_eq!(std::fs::read_to_string(&path)?, text);
    apply(&mut app)?;
    assert_eq!(app.i.km, 5000);
    assert_eq!(app.i.cargoes, "139");
    assert_eq!(app.i.delivered_kg, "80850.5");
    assert_eq!(
        std::fs::read_to_string(&path)?,
        text.replace(
            "total_driven_distance_km: 347",
            "total_driven_distance_km: 5000"
        )
        .replace(
            "total_transported_cargoes: 7",
            "total_transported_cargoes: 139"
        )
        .replace(
            "total_transported_weight: 52700",
            "total_transported_weight: 80850.5"
        )
    );
    press(&mut app, &ctx, "license_plate")?;
    app.i.plate = truck_save_studio::operation::plates::Plate::with_country(Game::Ets2, "russia");
    app.i.plate.text = "АВ0007".into();
    app.i.plate.region = "777".into();
    app.c.language = "en".into();
    press(&mut app, &ctx, "lpSave")?;
    apply(&mut app)?;
    assert_eq!(app.i.plate.region, "777");
    assert_eq!(app.i.plate.text, "АВ0007");
    assert_eq!(app.i.page, 2);
    assert_eq!(app.backups.len(), 4);
    assert!(
        app.save
            .as_ref()
            .unwrap()
            .plan(&[".tr".into()], Request::Fuel(100))
            .is_err()
    );
    Ok(())
}

#[test]
fn transfer_between_profiles_through_preview_and_confirmation() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = tuning_studio(tmp.path(), &ctx)?;
    app.i.page = 1;
    let target = app.scan.profiles[0].slots[0].path.join("game.sii");
    let source = app.scan.profiles[1].slots[0].path.join("game.sii");
    let old = std::fs::read(&target)?;
    let donor = std::fs::read(&source)?;
    let title = |path: &Path| format!("demo · {} · germany · Текущий · .a", leaf(path));
    let src = title(&app.scan.profiles[1].path);
    let dst = title(&app.scan.profiles[0].path);
    select_fleet_profile(&mut app, &ctx, 1)?;
    press(&mut app, &ctx, "tLoad")?;
    press_caption(&mut app, &ctx, &src)?;
    assert!(app.save.is_none());
    select_fleet_profile(&mut app, &ctx, 0)?;
    press(&mut app, &ctx, "tLoadTarget")?;
    press_caption(&mut app, &ctx, &dst)?;
    press(&mut app, &ctx, "tAll")?;
    app.c.language = "en".into();
    press(&mut app, &ctx, "tPreview")?;
    assert_eq!(std::fs::read(&target)?, old);
    let pending = app
        .pending
        .take()
        .ok_or_else(|| anyhow::anyhow!("preview"))?;
    let Pending::Edit(plan) = &pending else {
        anyhow::bail!("tuning plan")
    };
    assert_eq!(plan.path, target);
    assert_eq!(plan.tuning_source.as_ref().unwrap().0, source);
    app.confirm(&ctx, pending);
    settle(&mut app, &ctx)?;
    assert_ne!(std::fs::read(target)?, old);
    assert_eq!(std::fs::read(source)?, donor);
    assert_eq!(app.i.page, 1);
    assert_eq!(app.i.selected, ".a");
    assert_eq!(app.backups.len(), 1);
    Ok(())
}
#[test]
fn game_file_actions_stay_in_the_top_toolbar() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    theme::apply(&ctx, true, false);
    let root = tmp.path().join("game");
    let slot = root.join("profiles/demo/save/1");
    std::fs::create_dir_all(&slot)?;
    let path = slot.join("game.sii");
    let original = b"ScsC\x00test";
    std::fs::write(&path, original)?;
    let mut c = Config::default();
    c.documents_paths.insert(Game::Ets2, root);
    c.installs
        .entry(Game::Ets2)
        .or_insert_with(|| tmp.path().join("install"));
    let mut app = Studio::new(c, tmp.path().into(), &ctx);
    settle(&mut app, &ctx)?;
    app.i.page = 10;
    app.select_slot(Some(0), Some(0));
    let decoded = include_str!("../../tests/fixtures/sample_truck_game.sii");
    for lang in ["ru", "en"] {
        app.c.language = lang.into();
        for width in [490., 1150.] {
            let positions = |app: &mut Studio| {
                let output = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 1000.))),
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().show(ctx, |ui| app.body(ui));
                    },
                );
                let tr = app.tr();
                ["decryptShow", "gameText", "chooseSii", "source"].map(|key| {
                    output
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            Shape::Text(v) if v.galley.text() == tr(key) => {
                                Some(v.visual_bounding_rect())
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                })
            };
            app.reader.clear_preview();
            let before = positions(&mut app);
            app.reader.mock_decoded(path.clone(), original, decoded);
            let [reveal, save, choose, source] = positions(&mut app);
            assert_eq!(before[0], reveal);
            for button in [&reveal, &save, &choose, &source] {
                assert_eq!(button.len(), 1);
            }
            assert!(reveal[0].bottom() < choose[0].top());
            assert!(save[0].bottom() < choose[0].top());
            assert!(choose[0].bottom() < source[0].top());
            assert!(!reveal[0].intersects(save[0]));
            assert!(save[0].right() < width && reveal[0].right() < width);
        }
    }
    press(&mut app, &ctx, "gameText")?;
    assert!(app.pending.is_some() && app.reader.after == external::Editor::None);
    assert_eq!(std::fs::read(path)?, original);
    Ok(())
}

#[test]
fn decrypt_reveal_confirmation_and_restore() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut c = Config::default();
    c.documents_paths
        .insert(Game::Ets2, tmp.path().join("game"));
    c.installs
        .entry(Game::Ets2)
        .or_insert_with(|| tmp.path().join("install"));
    let mut app = Studio::new(c, tmp.path().into(), &ctx);
    settle(&mut app, &ctx)?;
    let path = tmp.path().join("game.sii");
    let original = b"ScsC\x00test";
    let decoded = include_str!("../../tests/fixtures/sample_truck_game.sii");
    std::fs::write(&path, original)?;
    app.i.page = 10;
    app.reader.mock_decoded(path.clone(), original, decoded);
    press(&mut app, &ctx, "decryptShow")?;
    assert!(app.reader.after == external::Editor::Explorer);
    assert_eq!(std::fs::read(&path)?, original);
    let pending = app
        .pending
        .take()
        .ok_or_else(|| anyhow::anyhow!("missing plan"))?;
    // CI checks the proposed action without starting external programs.
    // The opt-in desktop run exercises the Windows shell on this fixture.
    if std::env::var_os("TSS_TEST_EXPLORER").as_deref() != Some(std::ffi::OsStr::new("1")) {
        app.reader.after = external::Editor::None;
    }
    app.confirm(&ctx, pending);
    settle(&mut app, &ctx)?;
    assert_eq!(std::fs::read_to_string(&path)?, decoded);
    assert!(app.reader.after == external::Editor::None);
    assert_eq!(app.i.page, 10);
    app.c.language = "en".into();
    press(&mut app, &ctx, "undoText")?;
    let undo = app
        .pending
        .take()
        .ok_or_else(|| anyhow::anyhow!("missing restore"))?;
    app.confirm(&ctx, undo);
    settle(&mut app, &ctx)?;
    assert_eq!(std::fs::read(&path)?, original);
    Ok(())
}

#[test]
fn viewer_to_editor_to_confirmed_profile() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let game = tmp.path().join("game");
    let slot = game.join("profiles/demo/save/1");
    std::fs::create_dir_all(&slot)?;
    let path = slot.join("game.sii");
    let original = include_bytes!("../../tests/fixtures/sample_truck_game.sii");
    std::fs::write(&path, original)?;
    std::fs::write(
        slot.join("info.sii"),
        "SiiNunit\n{\nsave_container : .info {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
    )?;
    let mut c = Config::default();
    c.documents_paths.insert(Game::Ets2, game);
    c.installs
        .entry(Game::Ets2)
        .or_insert_with(|| tmp.path().join("install"));
    let mut app = Studio::new(c, tmp.path().into(), &ctx);
    settle(&mut app, &ctx)?;
    app.i.page = 10;
    app.select_slot(Some(0), Some(0));
    if std::env::var_os("TSS_TEST_EXPLORER").as_deref() == Some(std::ffi::OsStr::new("1")) {
        press(&mut app, &ctx, "decryptShow")?;
        assert_eq!(app.task, "showFile");
        assert!(app.pending.is_none() && app.backups.is_empty());
        assert_eq!(std::fs::read(&path)?, original);
    }
    press(&mut app, &ctx, "decrypt")?;
    assert_eq!(app.reader.input.as_ref(), Some(&path));
    assert_eq!(app.i.slot, Some(0));
    press(&mut app, &ctx, "editProfile")?;
    assert_eq!(app.i.page, 3);
    press(&mut app, &ctx, "boost")?;
    assert_eq!(app.drafts.len(), 1);
    app.c.language = "en".into();
    press(&mut app, &ctx, "saveProfile")?;
    let pending = app.pending.take().ok_or_else(|| anyhow::anyhow!("plan"))?;
    assert_eq!(std::fs::read(&path)?, original);
    app.confirm(&ctx, pending);
    settle(&mut app, &ctx)?;
    assert_eq!(app.i.page, 3);
    assert_eq!(app.i.original.money, Some(70_000_000));
    assert_eq!(app.i.original.xp, Some(575700));
    assert_eq!(app.i.original.adr, Some(63));
    assert!(app.show_report && app.drafts.is_empty() && app.reader.input.is_none());
    assert_eq!(app.backups.len(), 1);
    Ok(())
}
#[test]
fn updates_page_uses_local_notes_and_remembers_preferences() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut c: Config = serde_json::from_str(r#"{"language":"ru"}"#)?;
    assert!(c.check_updates_on_start);
    c.documents_paths
        .insert(Game::Ets2, tmp.path().join("game"));
    c.installs
        .entry(Game::Ets2)
        .or_insert_with(|| tmp.path().join("install"));
    let mut app = Studio::new(c, tmp.path().to_owned(), &ctx);
    settle(&mut app, &ctx)?;
    app.i.page = 8;
    press(&mut app, &ctx, "updates")?;
    assert_eq!(app.i.page, updates::PAGE);
    for (language, english) in [("ru", false), ("en", true)] {
        app.c.language = language.into();
        let tr = app.tr();
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 1000.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| app.body(ui));
            },
        );
        let labels = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(v) => Some(v.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(labels.contains(&tr("updateCheck")));
        let notes =
            truck_save_studio::update::changes(truck_save_studio::update::CHANGELOG, english);
        assert!(notes.iter().all(|line| labels.contains(&line.as_str())));
    }
    press(&mut app, &ctx, "updateAuto")?;
    assert!(!app.c.check_updates_on_start);
    let file = tmp.path().join("data/settings.json");
    app.c.save(&file)?;
    assert!(!Config::load(&file)?.check_updates_on_start);
    Ok(())
}

#[test]
fn map_save_skips_duplicate_discoveries_in_the_ui() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let game = tmp.path().join("game");
    let profile = game.join("profiles/demo");
    let text = "SiiNunit\n{\neconomy : .e {\n bank: .b\n player: .p\n visited_cities: 0\n visited_cities_count: 0\n companies: 1\n companies[0]: company.volatile.test.berlin\n discovered_roads: 0\n discovered_items: 1\n discovered_items[0]: 12345\n}\nplayer : .p {\n}\nbank : .b {\n money_account: 100\n}\ncompany : company.volatile.test.berlin {\n}\n}\n";
    for slot in ["1", "2"] {
        let dir = profile.join("save").join(slot);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("game.sii"), text)?;
        std::fs::write(
            dir.join("info.sii"),
            "SiiNunit\n{\nsave_container : .i {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
        )?;
    }
    std::fs::write(
        profile.join("profile.sii"),
        "SiiNunit\n{\nuser_profile : .profile {\n map_path: \"/map/europe.mbd\"\n active_mods: 0\n}\n}",
    )?;
    let mut c = Config::default();
    roads::write_map(
        &tmp.path().join("base_map.scs"),
        "europe",
        &[(3, 67890, 0, false)],
    )?;
    c.installs.insert(Game::Ets2, tmp.path().to_owned());
    c.documents_paths.insert(Game::Ets2, game);
    let mut app = Studio::new(c, tmp.path().into(), &ctx);
    settle(&mut app, &ctx)?;
    let p = &app.scan.profiles[0];
    let file = p.slots[0].path.join("game.sii");
    let donor = &p.slots[1];
    let title = format!("{} / {} · {}", p.name, leaf(&donor.path), donor.date);
    app.i.page = 4;
    app.select_slot(Some(0), Some(0));
    press(&mut app, &ctx, "editMap")?;
    for (lang, city, country) in [("en", "Berlin", "Germany"), ("ru", "Берлин", "Германия")]
    {
        app.c.language = lang.into();
        app.i.search = country.to_lowercase();
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 1200.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| app.body(ui));
            },
        );
        for title in [city, country] {
            assert!(
                output
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape, Shape::Text(text) if text.galley.text()==title)),
                "missing {title}"
            );
        }
    }
    app.i.search.clear();
    // Switching to the checkbox must discard the donor. Switching back
    // must discard the checkbox even in the other interface language.
    press(&mut app, &ctx, "keepRoads")?;
    press_caption(&mut app, &ctx, &title)?;
    press(&mut app, &ctx, "openRoads")?;
    press(&mut app, &ctx, "saveMap")?;
    let Some(Pending::Edit(plan)) = app.pending.take() else {
        anyhow::bail!("missing installed map preview")
    };
    assert!(plan.map_source.is_none() && plan.added_cities.is_empty());
    assert_eq!(plan.changes.len(), 1);
    assert!(std::str::from_utf8(plan.preview())?.contains("discovered_items[1]: 67890"));
    assert_eq!(std::fs::read_to_string(&file)?, text);
    for cities in [false, true] {
        if cities {
            press(&mut app, &ctx, "openCities")?;
            press(&mut app, &ctx, "openRoads")?;
        }
        press(&mut app, &ctx, "keepRoads")?;
        press_caption(&mut app, &ctx, &title)?;
        press(&mut app, &ctx, "saveMap")?;
        assert!(app.error.is_empty() && app.backups.is_empty());
        assert_eq!(std::fs::read_to_string(&file)?, text);
        if !cities {
            assert_eq!(app.notice, "nochange");
            assert!(app.pending.is_none() && app.drafts.is_empty());
            app.c.language = "en".into();
        }
    }
    let Some(Pending::Edit(plan)) = app.pending.take() else {
        anyhow::bail!("missing preview")
    };
    assert_eq!(plan.skipped, ["roadsUnchanged"]);
    assert_eq!(plan.added_cities, ["berlin"]);
    app.confirm(&ctx, Pending::Edit(plan));
    settle(&mut app, &ctx)?;
    assert!(app.show_report && app.report.contains("roadsUnchanged"));
    assert_eq!(app.backups.len(), 1);
    assert_eq!(app.world.cities_to_open, Some(0));
    assert!(std::fs::read_to_string(file)?.contains("discovered_items[0]: 12345"));
    Ok(())
}
#[test]
fn map_and_profile_drafts_survive_saving_the_other_page() -> Result<()> {
    for map_first in [true, false] {
        let tmp = tempfile::tempdir()?;
        let ctx = Context::default();
        let game = tmp.path().join("game");
        let slot = game.join("profiles/demo/save/1");
        std::fs::create_dir_all(&slot)?;
        let path = slot.join("game.sii");
        std::fs::write(
            &path,
            "SiiNunit\n{\neconomy : .e {\n bank: .b\n player: .p\n experience_points: 500\n visited_cities: 0\n visited_cities_count: 0\n companies: 1\n companies[0]: company.volatile.test.berlin\n discovered_roads: 0\n discovered_items: 0\n}\nplayer : .p {\n}\nbank : .b {\n money_account: 100\n}\ncompany : company.volatile.test.berlin {\n}\n}\n",
        )?;
        std::fs::write(
            slot.join("info.sii"),
            "SiiNunit\n{\nsave_container : .i {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
        )?;
        let mut c = Config::default();
        c.documents_paths.insert(Game::Ets2, game);
        c.installs
            .entry(Game::Ets2)
            .or_insert_with(|| tmp.path().join("install"));
        let mut app = Studio::new(c, tmp.path().into(), &ctx);
        settle(&mut app, &ctx)?;
        app.i.page = 4;
        app.select_slot(Some(0), Some(0));
        press(&mut app, &ctx, "editMap")?;
        assert_eq!(app.i.page, 4);
        press(&mut app, &ctx, "openCities")?;
        app.i.page = 3;
        press(&mut app, &ctx, "boost")?;
        for (n, map) in [map_first, !map_first].into_iter().enumerate() {
            app.i.page = if map { 4 } else { 3 };
            let page = app.i.page;
            press(&mut app, &ctx, if map { "saveMap" } else { "saveProfile" })?;
            let Some(Pending::Edit(plan)) = app.pending.take() else {
                anyhow::bail!("missing preview on page {page}")
            };
            assert_eq!(
                plan.operation_name,
                if map { "mapEdit" } else { "profileEdit" }
            );
            assert_eq!(plan.added_cities.len(), usize::from(map));
            assert_eq!(plan.changes.len(), 2);
            app.confirm(&ctx, Pending::Edit(plan));
            settle(&mut app, &ctx)?;
            assert_eq!(app.i.page, page);
            assert_eq!(app.backups.len(), n + 1);
            assert_eq!(app.drafts.is_empty(), n == 1);
            let saved = std::fs::read_to_string(&path)?;
            assert_eq!(saved.contains("visited_cities[0]: berlin"), map || n == 1);
            assert_eq!(saved.contains("money_account: 70000000"), !map || n == 1);
            app.show_report = false;
            app.c.language = "en".into();
        }
    }
    Ok(())
}
#[test]
fn scaled_pages() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut c = Config::default();
    c.documents_paths.insert(Game::Ets2, tmp.path().to_owned());
    c.installs
        .entry(Game::Ets2)
        .or_insert_with(|| tmp.path().join("install"));
    let mut app = Studio::new(c, tmp.path().into(), &ctx);
    for _tick in 0..1000 {
        app.poll(&ctx);
        if app.rx.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    ensure!(app.rx.is_none(), "scan timeout");
    let profile = tmp.path().join("profiles/demo");
    let slot = profile.join("save/1");
    std::fs::create_dir_all(&slot)?;
    std::fs::write(
        slot.join("game.sii"),
        include_bytes!("../../tests/fixtures/sample_truck_game.sii"),
    )?;
    std::fs::write(
        slot.join("info.sii"),
        "SiiNunit\n{\nsave_container : .info {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
    )?;
    let save = Save::load(Game::Ets2, &profile, &slot)?;
    app.world = Arc::new(World::from_save(&save));
    app.i.original = progress::Progress::read(&save);
    app.save = Some(Arc::new(save));
    app.i.page = 3;
    for (lang, skill, other) in [
        ("ru", "Дальние дистанции", "Long distance"),
        ("en", "Long distance", "Дальние дистанции"),
        ("ru", "Дальние дистанции", "Long distance"),
    ] {
        app.c.language = lang.into();
        let tr = app.tr();
        assert_eq!(field(&tr, "long_dist"), skill);
        assert_eq!(locale::value(&tr, "adr", "133"), "2 / 6");
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 1600.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| app.body(ui));
            },
        );
        let labels = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(labels.contains(&skill) && !labels.contains(&other));
        for key in [
            "mapEdit",
            "openCities",
            "openRoads",
            "roadsFrom",
            "saveMap",
            "citiesUnavailable",
        ] {
            assert!(!labels.contains(&tr(key)));
        }
        for key in [
            "adr",
            "long_dist",
            "heavy",
            "fragile",
            "urgent",
            "mechanical",
            "money_account",
            "experience_points",
        ] {
            assert!(!labels.contains(&key));
            assert!(labels.contains(&tr(key)));
        }
    }
    for ratio in [1., 1.25, 1.5, 2.] {
        for dark in [true, false] {
            for page in 0..PAGES.len() {
                app.i.page = page;
                let mut frame = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360., 960.) / ratio)),
                    ..Default::default()
                };
                frame
                    .viewports
                    .entry(ViewportId::ROOT)
                    .or_default()
                    .native_pixels_per_point = Some(ratio);
                let render = ctx.run(frame, |ctx| {
                    apply(ctx, dark, false);
                    app.nav(ctx);
                    CentralPanel::default().show(ctx, |ui| {
                        app.body(ui);
                    });
                });
                assert!(!render.shapes.is_empty());
                assert!(render.shapes.iter().all(|s| !s.clip_rect.any_nan()));
            }
        }
    }
    Ok(())
}
