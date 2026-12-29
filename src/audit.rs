use std::path::Path;
use truck_save_studio::{
    config::{Config, Game},
    detector::{Format, scan},
    operation::Save,
};
pub fn audit(dir: &Path, decoder: Option<&Path>) -> anyhow::Result<()> {
    use std::io::Write;
    let mut log =
        std::fs::File::create_new(dir.join(format!("audit-{}.log", uuid::Uuid::new_v4())))?;
    for g in [Game::Ets2, Game::Ats] {
        let c = Config {
            last_game: g,
            ..Default::default()
        };
        let list = scan(&c);
        writeln!(
            log,
            "{} profiles {} install {} errors {}",
            g.short(),
            list.profiles.len(),
            list.install.is_some(),
            list.errors.len()
        )?;
        let mut previous = None;
        for format in [Format::Text, Format::ScsC] {
            if let Some((p, s)) = list
                .profiles
                .iter()
                .filter(|p| p.path.parent() == Some(&c.root().join("profiles")))
                .flat_map(|p| p.slots.iter().map(move |s| (p, s)))
                .filter(|(_, s)| s.format == format)
                .max_by_key(|(_, s)| &s.date)
            {
                match Save::load(g, &p.path, &s.path, decoder) {
                    Ok(save) => {
                        if format == Format::ScsC {
                            use truck_save_studio::{
                                backup::{Store, digest, read},
                                operation::text,
                            };
                            let store = Store {
                                game: g,
                                root: c.root(),
                                base: dir.with_file_name("backups"),
                            };
                            let file = &save.file;
                            let bytes = file.doc.serialize_sii();
                            let conversion = text::plan(
                                &store,
                                &file.path,
                                file.format,
                                &file.hash,
                                std::str::from_utf8(bytes)?,
                            )
                            .map(|plan| plan.preview() == bytes && plan.profile == p.path)
                            .map_err(|e| e.to_string());
                            let unchanged = digest(&read(&file.path)?) == file.hash;
                            writeln!(
                                log,
                                "game.sii -> UTF-8 dry-run {conversion:?}, unchanged {unchanged}"
                            )?;
                        }
                        let world = truck_save_studio::world::World::from_save(&save);
                        if save.supported()
                            && save.uses_standard_map()
                            && let Some(install) = list.install.as_deref()
                        {
                            let roads = save
                                .installed_map_changes(false, install)
                                .map(|preview| {
                                    preview.map(|plan| {
                                        plan.changes
                                            .into_iter()
                                            .map(|item| {
                                                (item.field, item.old_value, item.new_value)
                                            })
                                            .collect::<Vec<_>>()
                                    })
                                })
                                .map_err(|err| format!("{err:#}"));
                            let unchanged = truck_save_studio::backup::digest(
                                &truck_save_studio::backup::read(&save.file.path)?,
                            ) == save.file.hash;
                            writeln!(
                                log,
                                "roads without donor dry-run {roads:?}, unchanged {unchanged}"
                            )?;
                        }
                        let mut probes = vec![];
                        let mut edit =
                            truck_save_studio::operation::progress::Progress::read(&save);
                        edit.boost(g);
                        let profile = save
                            .profile_plan(&edit)
                            .map(|p| p.changes.len())
                            .map_err(|e| e.to_string());
                        if world.cities_to_open.is_some_and(|n| n > 0) {
                            let map = save
                                .map_plan(true, None)
                                .map(|plan| plan.added_cities.len())
                                .map_err(|e| e.to_string());
                            writeln!(log, "map dry-run {map:?}")?;
                        }
                        writeln!(
                            log,
                            "profile dry-run {profile:?}, available cities {:?}",
                            world.cities_to_open
                        )?;
                        if let Some(v) = save.vehicles.iter().find(|v| v.owned && !v.trailer) {
                            for r in [
                                truck_save_studio::operation::Request::Mileage(1201),
                                truck_save_studio::operation::Request::Fuel(65),
                                truck_save_studio::operation::Request::Repair,
                            ] {
                                probes.push(
                                    save.plan(std::slice::from_ref(&v.id), r)
                                        .map(|p| p.changes.len())
                                        .map_err(|e| e.to_string()),
                                );
                            }
                        }
                        probes.push(
                            save.plan(&[], truck_save_studio::operation::Request::Money(500))
                                .map(|p| p.changes.len())
                                .map_err(|e| e.to_string()),
                        );
                        writeln!(
                            log,
                            "cities {} offers {} dry-run {:?}",
                            world.cities.len(),
                            world.offers.len(),
                            probes
                        )?;
                        writeln!(
                            log,
                            "{format:?} • {} units • {} vehicles • {} owned • schema {} • {} • {} deps • {} mods • {:?}",
                            save.file.doc.units.len(),
                            save.vehicles.len(),
                            save.vehicles.iter().filter(|v| v.owned).count(),
                            save.version,
                            save.supported(),
                            save.dependencies.len(),
                            save.active_mods.len(),
                            save.errors
                        )?;
                        if format == Format::Text {
                            previous = Some(save);
                        } else if let Some(target) = &previous
                            && target.profile == save.profile
                            && target.version == save.version
                        {
                            let changes = target
                                .map_changes(true, Some(&save))
                                .map(|plan| {
                                    plan.map(|p| (p.added_cities.len(), p.map_source.is_some()))
                                })
                                .map_err(|e| e.to_string());
                            writeln!(
                                log,
                                "map pair dry-run (cities, new roads or items) {changes:?}"
                            )?;
                        }
                    }
                    Err(e) => writeln!(
                        log,
                        "{format:?} • {}",
                        e.to_string().lines().next().unwrap_or("?")
                    )?,
                }
            }
        }
    }
    Ok(())
}
