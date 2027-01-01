use super::pages::combo;
use super::*;
use egui_extras::{Column, TableBuilder};
use truck_save_studio::geography::{self, Name};
use truck_save_studio::places::Places;

fn correct_script(name: &str, ru: bool) -> bool {
    let cyrillic = name.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё'));
    if ru {
        cyrillic
    } else {
        !cyrillic && name.chars().any(|c| c.is_ascii_alphabetic())
    }
}

// Fix known mixed-script labels only. Leave user edits and abbreviations intact.
fn map_label(name: &str) -> &str {
    match name {
        "Чилeгон" => "Чилегон",
        "Ершoв" => "Ершов",
        "Kалыбай" => "Калыбай",
        "O-Барко-де-Вальдеоррас" => "О-Барко-де-Вальдеоррас",
        "Шалkар" => "Шалкар",
        "Лагерь Бaрнео" => "Лагерь Барнео",
        _ => name,
    }
}

#[derive(Default)]
pub(super) struct ModNames {
    pub(super) mods: Vec<String>,
    names: Places,
    pub(super) geo: std::cell::RefCell<HashMap<String, Option<Name>>>,
    pub(super) approximate: std::cell::RefCell<HashMap<String, String>>,
    pending: Option<mpsc::Receiver<Places>>,
}

impl Studio {
    fn poll_map_names(&mut self, ctx: &Context) {
        if let Some(save) = &self.save
            && save.active_mods != self.map_names.mods
        {
            let root = self.c.root();
            let mods = save.active_mods.clone();
            let (tx, rx) = mpsc::channel();
            self.map_names = ModNames {
                mods: mods.clone(),
                pending: Some(rx),
                ..Default::default()
            };
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let names = Places::active(&root, &mods);
                if tx.send(names).is_ok() {
                    ctx.request_repaint();
                }
            });
        }
        if let Some(rx) = &self.map_names.pending {
            match rx.try_recv() {
                Ok(names) => {
                    self.map_names.names = names;
                    self.map_names.geo.get_mut().clear();
                    self.map_names.approximate.get_mut().clear();
                    self.map_names.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.map_names.pending = None,
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(500))
                }
            }
        }
    }
    fn scan_mods(&mut self, ui: &mut Ui) {
        let t = self.tr();
        if ui.button(t("mapscan")).clicked() {
            let r = self.c.root();
            let i = self.scan.install.clone();
            self.start(ui.ctx(), "mapscan", move || {
                Ok(Reply::Mods(Arc::new(Catalog::scan(&r, i.as_deref()))))
            })
        }
    }
    pub(super) fn map(&mut self, ui: &mut Ui) {
        self.poll_map_names(ui.ctx());
        let t = self.tr();
        if let Some(save) = self.save.clone() {
            self.map_editor(ui, &save);
            ui.add_space(8.);
        }
        let w = self.world.clone();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                badge(ui, &format!("{}   {}", t("cities"), w.cities.len()));
                badge(
                    ui,
                    &format!(
                        "{}   {}",
                        t("base"),
                        w.cities.values().map(Vec::len).sum::<usize>()
                    ),
                );
                self.scan_mods(ui);
                if self.map_names.pending.is_some() {
                    ui.spinner();
                    ui.weak(t("loadingPlaces"));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(TextEdit::singleline(&mut self.i.search).hint_text(t("placeSearch")));
            });
            let q = self.i.search.trim().to_lowercase();
            let mut rows = w
                .cities
                .iter()
                .filter_map(|(id, bases)| {
                    let city = self.city_name(id);
                    let country = self.city_country(&t, id);
                    let key = city.to_lowercase();
                    (q.is_empty()
                        || id.contains(&q)
                        || key.contains(&q)
                        || country.to_lowercase().contains(&q)
                        || self.geographic_name(id).is_some_and(|n| {
                            n.ru.to_lowercase().contains(&q) || n.en.to_lowercase().contains(&q)
                        })
                        || self.definition(id).is_some_and(|d| {
                            d.original.to_lowercase().contains(&q) || d.country.contains(&q)
                        }))
                    .then_some((key, id, bases.len(), city, country))
                })
                .collect::<Vec<_>>();
            rows.sort_by(|a, b| a.0.cmp(&b.0));
            scroll::with_bars(ui, false, |ui| {
                TableBuilder::new(ui)
                    .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .striped(true)
                    .max_scroll_height(250.)
                    .column(Column::remainder().clip(true))
                    .column(Column::remainder().clip(true))
                    .column(Column::auto())
                    .header(28., |mut row| {
                        for k in ["city", "country", "base"] {
                            row.col(|ui| {
                                ui.strong(t(k));
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(28., rows.len(), |mut row| {
                            let (_, id, count, title, country) = &rows[row.index()];
                            row.col(|ui| {
                                if ui
                                    .selectable_label(self.i.city == **id, title)
                                    .on_hover_text(format!("{title} · {id}"))
                                    .clicked()
                                {
                                    self.i.city = (*id).clone();
                                    self.i.translation.clear()
                                }
                            });
                            row.col(|ui| {
                                ui.add(Label::new(country).truncate())
                                    .on_hover_text(country);
                            });
                            row.col(|ui| {
                                ui.label(count.to_string());
                            });
                        })
                    })
            });
            if let Some(bases) = w.cities.get(&self.i.city) {
                let id = self.i.city.clone();
                let (name, approximate) = self.display_city(&id);
                label(ui, t("city"), name);
                label(ui, t("country"), self.city_country(&t, &id));
                self.choose_country(ui, &t, &id);
                if approximate {
                    ui.weak(t("geoApprox"));
                }
                label(ui, "ID", &id);
                if let Some(city) = self.definition(&id) {
                    label(ui, t("origin"), &city.original);
                    label(ui, t("source"), &city.source);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.text_edit_singleline(&mut self.i.translation);
                    if ui.button(t("translate")).clicked() && !self.i.translation.trim().is_empty()
                    {
                        self.c
                            .translations
                            .insert(self.key(&id), self.i.translation.trim().into());
                    }
                });
                ui.label(bases.join("   "));
            }
        });
        card(ui, |ui| {
            ui.strong(t("progress"));
            for (k, v) in &w.progress {
                ui.collapsing(format!("{}    {}", field(&t, k), v.len()), |ui| {
                    ui.label(
                        v.iter()
                            .take(200)
                            .map(|id| {
                                if k == "visited_cities" {
                                    self.city_name(id)
                                } else {
                                    id.clone()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("   "),
                    );
                });
            }
            ui.collapsing(format!("{}   {}", t("garages"), w.garages.len()), |ui| {
                ScrollArea::vertical()
                    .id_salt("garages")
                    .max_height(225.)
                    .show_list_rows(ui, 24., w.garages.len(), |ui, range| {
                        for i in range {
                            if let Some((id, status)) = w.garages[i].split_once(" • status ") {
                                let city = id
                                    .strip_prefix("garage.")
                                    .map(|c| self.city_name(c))
                                    .unwrap_or_else(|| id.to_owned());
                                ui.label(format!("{city}   •   {} {status}", t("status")))
                                    .on_hover_text(id);
                            }
                        }
                    });
            });
            self.compare(ui);
        });
    }
    fn definition(&self, id: &str) -> Option<&truck_save_studio::places::City> {
        self.map_names
            .names
            .cities
            .get(id)
            .or_else(|| self.scan.places.cities.get(id))
            .or_else(|| {
                self.catalog
                    .names
                    .get(id)
                    .filter(|a| a.len() == 1)
                    .and_then(|a| a.first())
            })
    }
    fn key(&self, id: &str) -> String {
        let game = self.c.last_game.short();
        let source = self
            .definition(id)
            .map(|a| a.source.as_str())
            .unwrap_or("save");
        // Preserve the original Russian translation keys across upgrades.
        if self.c.language == "en" {
            format!("en|{game}|{source}|{id}")
        } else {
            format!("{game}|{source}|{id}")
        }
    }
    pub(super) fn country_key(&self, id: &str) -> String {
        let source = self.definition(id).map_or("save", |c| c.source.as_str());
        format!("country|{}|{source}|{id}", self.c.last_game.short())
    }
    fn chosen_country(&self, id: &str) -> Option<Name> {
        if self.c.translations.is_empty() {
            return None;
        }
        geography::country(self.c.translations.get(&self.country_key(id))?)
    }
    fn region_id<'a>(&'a self, id: &str) -> Option<&'a str> {
        self.definition(id)
            .map(|d| d.country.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| self.fallback_city(id).map(|v| v.2))
    }
    fn geographic_name(&self, id: &str) -> Option<Name> {
        if let Some(value) = self.map_names.geo.borrow().get(id) {
            return *value;
        }
        let region = self
            .chosen_country(id)
            .map(|c| c.iso)
            .or_else(|| self.region_id(id))
            .unwrap_or("");
        let original = self.definition(id).map_or("", |d| d.original.as_str());
        let result = match self.c.last_game {
            Game::Ets2 => geography::ets2_name(id, region),
            Game::Ats => None,
        }
        .or_else(|| geography::lookup(id, original, region));
        self.map_names
            .geo
            .borrow_mut()
            .insert(id.to_owned(), result);
        result
    }
    fn choose_country(&mut self, ui: &mut Ui, t: &Tr, id: &str) {
        let ru = self.c.language == "ru";
        let old = self.chosen_country(id);
        let mut choice = old;
        if old.is_none() && self.region_id(id).is_none() && self.geographic_name(id).is_some() {
            ui.weak(t("geoGuess"));
        }
        ComboBox::from_id_salt("city_country_override")
            .selected_text(old.map_or(t("geoAuto"), |c| c.label(ru)))
            .dropdown(ui, |ui| {
                ui.choice(&mut choice, None, t("geoAuto"));
                let mut countries = geography::COUNTRIES.clone();
                countries.sort_by_key(|c| c.label(ru));
                for c in countries {
                    ui.choice(&mut choice, Some(c), c.label(ru));
                }
            });
        if old != choice {
            let key = self.country_key(id);
            if let Some(c) = choice {
                self.c.translations.insert(key, c.iso.into());
            } else {
                self.c.translations.remove(&key);
            }
            self.map_names.geo.get_mut().remove(id);
            self.map_names.approximate.get_mut().remove(id);
        }
    }
    pub(super) fn city_name(&self, id: &str) -> String {
        self.display_city(id).0
    }
    // The flag describes the selected label only. A cached approximation
    // must not mark a later manual translation or an English label.
    pub(super) fn display_city(&self, id: &str) -> (String, bool) {
        let ru = self.c.language == "ru";
        if !self.c.translations.is_empty() {
            if let Some(name) = self.c.translations.get(&self.key(id)) {
                return (name.clone(), false);
            }
            let prefix = if ru { "" } else { "en|" };
            if let Some(old) = self
                .c
                .translations
                .get(&format!("{prefix}{}|save|{id}", self.c.last_game.short()))
            {
                return (old.clone(), false);
            }
        }
        if let Some(city) = self.definition(id) {
            let name = [
                self.map_names.names.label(&city.key, ru),
                self.map_names.names.label(id, ru),
                self.catalog
                    .locales
                    .get(&city.source)
                    .and_then(|p| p.label(&city.key, ru)),
                self.scan.places.label(&city.key, ru),
                self.scan
                    .places
                    .cities
                    .get(id)
                    .and_then(|c| self.scan.places.label(&c.key, ru)),
            ]
            .into_iter()
            .flatten()
            .find(|s| correct_script(s, ru));
            if let Some(name) = name {
                return (map_label(name).to_owned(), false);
            }
            if ru && correct_script(&city.original, true) {
                return (map_label(&city.original).to_owned(), false);
            }
        }
        if let Some((russian, english, _)) = self.fallback_city(id) {
            return (if ru { russian } else { english }.into(), false);
        }
        let original = self.definition(id).map_or(id, |d| d.original.as_str());
        if !ru && original != id && correct_script(original, false) {
            return (original.to_owned(), false);
        }
        let place = self.geographic_name(id);
        if let Some(city) = place {
            let name = city.label(ru);
            if !name.is_empty() {
                return (name.to_owned(), false);
            }
        }
        if !ru && correct_script(original, true) {
            return (geography::romanize(original), false);
        }
        if ru {
            if let Some(name) = self.map_names.approximate.borrow().get(id) {
                return (name.clone(), true);
            }
            let readable = if original == id {
                place
                    .map(|p| p.en)
                    .or_else(|| self.definition(id).map(|d| d.original.as_str()))
            } else {
                Some(original)
            };
            if let Some(name) = readable.and_then(geography::approximate) {
                self.map_names
                    .approximate
                    .borrow_mut()
                    .insert(id.to_owned(), name.clone());
                return (name, true);
            }
        }
        (original.to_owned(), false)
    }
    fn fallback_city(&self, id: &str) -> Option<(&'static str, &'static str, &'static str)> {
        Some(match (self.c.last_game, id) {
            (Game::Ets2, "berlin") => ("Берлин", "Berlin", "germany"),
            (Game::Ets2, "munchen") => ("Мюнхен", "Munich", "germany"),
            (Game::Ets2, "london") => ("Лондон", "London", "uk"),
            (Game::Ets2, "paris") => ("Париж", "Paris", "france"),
            (Game::Ats, "las_vegas") => ("Лас-Вегас", "Las Vegas", "usa"),
            (Game::Ats, "los_angeles") => ("Лос-Анджелес", "Los Angeles", "usa"),
            (Game::Ets2, "artand") => ("Артанд", "Ártánd", "hungary"),
            (Game::Ets2, "europoort") => ("Европорт", "Europoort", "netherlands"),
            (Game::Ets2, "giurgiu") => ("Джурджу", "Giurgiu", "romania"),
            (Game::Ets2, "hamzabeyli") => ("Хамзабейли", "Hamzabeyli", "turkey"),
            (Game::Ets2, "kapikule") => ("Капыкуле", "Kapıkule", "turkey"),
            (Game::Ets2, "nadlac") => ("Нэдлак", "Nădlac", "romania"),
            (_, "x_village") => ("Зимняя страна", "Winterland", "x_land"),
            _ => return None,
        })
    }
    pub(super) fn city_country(&self, t: &Tr, id: &str) -> String {
        let city = self.definition(id);
        let ru = self.c.language == "ru";
        if let Some(chosen) = self.chosen_country(id) {
            return chosen.label(ru).to_owned();
        }
        let Some(region) = self.region_id(id) else {
            return self
                .geographic_name(id)
                .and_then(|n| geography::country(n.iso))
                .map_or(t("notfound"), |c| c.label(ru))
                .to_owned();
        };
        if self.scan.places.region(region, ru).is_some() || locale::country(t, region) != region {
            return self.country_name(t, region);
        }
        if let Some(c) = geography::country(region) {
            return c.label(ru).to_owned();
        }
        if let Some((name, _)) = city
            .and_then(|c| self.catalog.locales.get(&c.source))
            .and_then(|p| p.region(region, ru))
            && !name.is_empty()
            && name != "_"
            && !name.contains("@@")
        {
            return name.to_owned();
        }
        self.country_name(t, region)
    }
    fn country_name(&self, t: &Tr, region: &str) -> String {
        let ru = self.c.language == "ru";
        if self.c.last_game == Game::Ats
            && let Some((name, true)) = self.scan.places.region(region, ru)
        {
            return format!("{} · {name}", t("country.usa"));
        }
        let translated = locale::country(t, region);
        if translated != region {
            return translated.to_owned();
        }
        if let Some(c) = geography::country(region) {
            return c.label(ru).to_owned();
        }
        if let Some((name, state)) = self
            .scan
            .places
            .region(region, ru)
            .or_else(|| self.map_names.names.region(region, ru))
        {
            if state && self.c.last_game == Game::Ats {
                return format!("{} · {name}", t("country.usa"));
            }
            if !name.is_empty() && name != "_" && !name.contains("@@") {
                return name.to_owned();
            }
        }
        t("notfound").to_owned()
    }
    pub(super) fn jobs(&mut self, ui: &mut Ui) {
        self.poll_map_names(ui.ctx());
        let t = self.tr();
        let w = self.world.clone();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.i.market, false, t("freightMarket"));
                ui.selectable_value(&mut self.i.market, true, t("cargoMarket"));
            });
            for origin in [true, false] {
                ui.push_id(origin, |ui| {
                    let (mut country, mut city, mut base) = if origin {
                        (
                            self.i.from_country.clone(),
                            self.i.from_city.clone(),
                            self.i.from.clone(),
                        )
                    } else {
                        (
                            self.i.to_country.clone(),
                            self.i.to_city.clone(),
                            self.i.to.clone(),
                        )
                    };
                    ui.strong(t(if origin { "source" } else { "target" }));
                    let countries = w
                        .cities
                        .keys()
                        .filter_map(|id| {
                            self.definition(id)
                                .map(|d| d.country.clone())
                                .filter(|c| !c.is_empty())
                        })
                        .collect::<std::collections::BTreeSet<_>>();
                    let before = country.clone();
                    if !countries.is_empty() {
                        ComboBox::from_label(t("country"))
                            .selected_text(if country.is_empty() {
                                t("all").to_owned()
                            } else {
                                self.country_name(&t, &country)
                            })
                            .dropdown(ui, |ui| {
                                ui.choice(&mut country, String::new(), t("all"));
                                for id in countries {
                                    ui.choice(&mut country, id.clone(), self.country_name(&t, &id))
                                        .on_hover_text(id);
                                }
                            });
                    }
                    if country != before {
                        city.clear();
                        base.clear()
                    }
                    let before = city.clone();
                    ComboBox::from_label(t("city"))
                        .width(210.)
                        .selected_text(if city.is_empty() {
                            "—".to_owned()
                        } else {
                            self.city_name(&city)
                        })
                        .dropdown(ui, |ui| {
                            ui.choice(&mut city, String::new(), "—");
                            for (id, sites) in &w.cities {
                                if !sites.is_empty()
                                    && (country.is_empty()
                                        || self
                                            .definition(id)
                                            .is_some_and(|d| d.country == country))
                                {
                                    ui.choice(&mut city, id.clone(), self.city_name(id));
                                }
                            }
                        });
                    if city != before {
                        base.clear()
                    }
                    combo(
                        ui,
                        t("base"),
                        &mut base,
                        w.cities
                            .iter()
                            .filter(|(k, _)| {
                                (city.is_empty() || **k == city)
                                    && (country.is_empty()
                                        || self.definition(k).is_some_and(|d| d.country == country))
                            })
                            .flat_map(|(_, v)| v.iter().cloned()),
                    );
                    if origin {
                        self.i.from_country = country;
                        self.i.from_city = city;
                        self.i.from = base;
                    } else {
                        self.i.to_country = country;
                        self.i.to_city = city;
                        self.i.to = base;
                    }
                });
            }
            combo(ui, t("cargo"), &mut self.i.cargo, w.cargo.iter().cloned());
            if self.i.market {
                let owned = self
                    .save
                    .iter()
                    .flat_map(|s| s.vehicles.iter())
                    .filter(|v| v.current && v.owned && v.trailer)
                    .map(|v| v.id.clone());
                combo(ui, t("trailer"), &mut self.i.trailer, owned);
                ui.label(t("trailerNeeded"));
            }
            let matches = w
                .offers
                .iter()
                .filter(|o| {
                    (self.i.from_city.is_empty()
                        || o.from
                            .rsplit_once('.')
                            .is_some_and(|(_, city)| city == self.i.from_city))
                        && (self.i.to_city.is_empty()
                            || o.to
                                .rsplit_once('.')
                                .is_some_and(|(_, city)| city == self.i.to_city))
                        && (self.i.from_country.is_empty()
                            || o.from
                                .rsplit_once('.')
                                .and_then(|(_, city)| self.definition(city))
                                .is_some_and(|d| d.country == self.i.from_country))
                        && (self.i.to_country.is_empty()
                            || o.to
                                .rsplit_once('.')
                                .and_then(|(_, city)| self.definition(city))
                                .is_some_and(|d| d.country == self.i.to_country))
                        && (self.i.from.is_empty() || o.from == self.i.from)
                        && (self.i.to.is_empty() || o.to == self.i.to)
                        && (self.i.cargo.is_empty() || o.cargo == self.i.cargo)
                })
                .collect::<Vec<_>>();
            if primary(ui, t("check")) {
                self.i.validated = true
            }
            if self.i.validated {
                let ok = !self.i.market
                    && !matches.is_empty()
                    && !self.i.from.is_empty()
                    && !self.i.to.is_empty()
                    && !self.i.cargo.is_empty()
                    && self.i.from != self.i.to;
                ui.label(t(if ok { "linked" } else { "invalid" }));
                ui.colored_label(ui.visuals().warn_fg_color, t("market"));
            }
            ui.weak(t("only"));
            if !self.i.market {
                label(ui, t("offers"), matches.len());
                ScrollArea::vertical().max_height(240.).show_list_rows(
                    ui,
                    28.,
                    matches.len(),
                    |ui, rows| {
                        for i in rows {
                            let o = matches[i];
                            if ui
                                .add(
                                    Button::new(format!("{} → {}  /  {}", o.from, o.to, o.cargo))
                                        .truncate(),
                                )
                                .on_hover_text(format!("{} • {}", o.id, o.trailer))
                                .clicked()
                            {
                                self.i.from = o.from.clone();
                                self.i.to = o.to.clone();
                                self.i.cargo = o.cargo.clone();
                                self.i.from_city =
                                    o.from.rsplit('.').next().unwrap_or_default().into();
                                self.i.to_city = o.to.rsplit('.').next().unwrap_or_default().into();
                            }
                        }
                    },
                );
            }
        });
    }
    pub(super) fn backups(&mut self, ui: &mut Ui) {
        let t = self.tr();
        let root = self.store().base;
        ui.label(root.display().to_string());
        if ui.button(t("openBackup")).clicked() {
            self.open(&root)
        }
        if self.backups.is_empty() {
            ui.weak(t("empty"));
        }
        for index in 0..self.backups.len() {
            let b = &self.backups[index];
            let m = &b.manifest;
            let mut open = None;
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    badge(ui, m.game.short());
                    ui.strong(t(if m.operation == "restore" {
                        "copyName"
                    } else {
                        &m.operation
                    }));
                    ui.label(
                        chrono::DateTime::parse_from_rfc3339(&m.time)
                            .map(|d| d.format("%Y-%m-%d   %H:%M:%S").to_string())
                            .unwrap_or_else(|_| m.time.clone()),
                    );
                });
                ui.label(format!(
                    "{}   /   {}",
                    m.profile.display(),
                    m.slot.as_deref().unwrap_or("—")
                ));
                label(
                    ui,
                    t("files"),
                    format!(
                        "{}   •   {:.1} {}",
                        m.files.len(),
                        m.files.iter().map(|e| e.size as f64).sum::<f64>() / 1024.,
                        t("kib")
                    ),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button(t("open")).clicked() {
                        open = Some(b.dir.clone())
                    }
                    if ui.button(t("restore")).clicked() {
                        self.pending = Some(Pending::Restore(Box::new(b.clone())))
                    }
                    if ui.button(t("trash")).clicked() {
                        self.pending = Some(Pending::Trash(Box::new(b.clone())))
                    }
                });
            });
            if let Some(p) = open {
                self.open(&p)
            }
        }
    }
    pub(super) fn diagnostics(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            label(ui, t("path"), self.c.root().display());
            if let Some(i) = &self.scan.install {
                label(ui, t("install"), i.display())
            }
            label(ui, t("version"), &self.scan.version);
            label(ui, t("profiles"), self.scan.profiles.len());
            label(
                ui,
                t("slots"),
                self.scan
                    .profiles
                    .iter()
                    .map(|p| p.slots.len())
                    .sum::<usize>(),
            );
            label(ui, t("decoder"), "SII_Decrypt 1.5.3 · x64");
            for e in &self.scan.errors {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!(
                        "{} • {}",
                        t("fileError"),
                        e.split(" • ").next().unwrap_or_default()
                    ),
                )
                .on_hover_text(e);
            }
            list(ui, "DLC", &self.scan.dlc);
            list(ui, "game.log.txt", &self.scan.log_mods);
            if let Some(s) = &self.save {
                ui.separator();
                label(
                    ui,
                    t("format"),
                    format!("{}   /   {}", s.file.format.label(), s.version),
                );
                label(ui, t("units"), s.file.doc.units.len());
                let files = s
                    .files
                    .iter()
                    .map(|row| {
                        row.split_whitespace()
                            .map(|token| match token {
                                "uset" => t("parameters"),
                                "config_lines" => t("controls"),
                                _ => token,
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect::<Vec<_>>();
                list(ui, t("files"), &files);
                ui.label(t(if s.supported() { "supported" } else { "schema" }));
                for e in &s.errors {
                    let (name, detail) = e.split_once(" • ").unwrap_or(("", e));
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("{name}  {}", feedback(&t, detail)),
                    )
                    .on_hover_text(e);
                }
                list(ui, t("deps"), &s.dependencies);
                list(ui, t("order"), &s.active_mods);
                label(ui, t("invalid"), self.world.invalid);
                label(ui, t("offers"), self.world.offers.len());
            }
        });
        card(ui, |ui| {
            ui.strong(t("mods"));
            self.scan_mods(ui);
            ui.weak(t("unverified"));
            let c = &self.catalog;
            for (k, n) in &c.counts {
                label(ui, &field(&t, k), n)
            }
            list(ui, t("archives"), &c.sources);
            let deps = c
                .deps
                .iter()
                .map(|s| {
                    s.split(" • ")
                        .map(|v| {
                            if v.starts_with("dlc_dependencies") {
                                t("modDependency")
                            } else if v.starts_with("compatible_versions") {
                                t("compatibleVersions")
                            } else {
                                v
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" • ")
                })
                .collect::<Vec<_>>();
            list(ui, t("deps"), &deps);
            list(ui, t("conflicts"), &c.conflicts);
            ui.collapsing(
                format!("{}   {}", t("warning"), c.diagnostics.len()),
                |ui| {
                    ScrollArea::vertical()
                        .id_salt("archiveWarnings")
                        .max_height(225.)
                        .show_list_rows(ui, 24., c.diagnostics.len(), |ui, range| {
                            for i in range {
                                let raw = &c.diagnostics[i];
                                ui.add(
                                    Label::new(format!(
                                        "{} • {}",
                                        raw.split(" • ").next().unwrap_or_default(),
                                        t("archiveError")
                                    ))
                                    .truncate(),
                                )
                                .on_hover_text(raw);
                            }
                        });
                },
            );
        });
    }
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(t("language"));
                for (lang, name) in [("ru", "Русский"), ("en", "English")] {
                    if ui
                        .selectable_value(&mut self.c.language, lang.into(), name)
                        .changed()
                    {
                        self.i.translation.clear();
                        ui.ctx().request_discard("language");
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.strong(t("theme"));
                for k in ["dark", "light"] {
                    ui.selectable_value(&mut self.c.theme, k.into(), t(k));
                }
                let mut compact = self.c.density == "compact";
                if ui.checkbox(&mut compact, t("compact")).changed() {
                    self.c.density = if compact { "compact" } else { "comfortable" }.into()
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.c.check_updates_on_start, t("updateAuto"));
                if ui.button(t("updates")).clicked() {
                    self.i.page = updates::PAGE;
                }
            });
        });
        card(ui, |ui| {
            ui.strong(t("decoderBuiltIn"));
            ui.weak(t("decoderCopy"));
            if ui.button(t("chooseSii")).clicked() {
                self.choose_sii(ui.ctx());
            }
            let g = self.c.last_game;
            for k in ["root", "install", "path"] {
                ui.separator();
                ui.strong(t(k));
                let p = match k {
                    "root" => self.store().base,
                    "path" => self.c.root(),
                    _ => self.scan.install.clone().unwrap_or_default(),
                };
                ui.label(p.display().to_string());
                ui.push_id(k, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(t("choose")).clicked()
                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                        {
                            match k {
                                "root" => self.c.backup_root = Some(p),
                                "path" => {
                                    self.c.documents_paths.insert(g, p);
                                }
                                _ => {
                                    self.c.installs.insert(g, p);
                                }
                            }
                            self.refresh(ui.ctx())
                        }
                        if ui.button(t("clear")).clicked() {
                            match k {
                                "root" => self.c.backup_root = None,
                                "path" => {
                                    self.c.documents_paths.remove(&g);
                                }
                                _ => {
                                    self.c.installs.remove(&g);
                                }
                            }
                            self.refresh(ui.ctx())
                        }
                    });
                });
            }
        });
        card(ui, |ui| {
            ui.strong(t("config"));
            for key in ["g_console", "g_developer"] {
                if ui.button(t(key)).clicked() {
                    let game = self.c.last_game;
                    let root = self.c.root();
                    self.start(ui.ctx(), "preview", move || {
                        Ok(Reply::Plan(Arc::new(config_plan(game, &root, key)?)))
                    });
                }
            }
        });
    }
}
fn list(ui: &mut Ui, title: &str, values: &[String]) {
    ui.collapsing(format!("{title}   {}", values.len()), |ui| {
        ScrollArea::vertical()
            .id_salt(title)
            .max_height(225.)
            .show_list_rows(ui, 24., values.len(), |ui, range| {
                for i in range {
                    ui.add(Label::new(format!("{}    {}", i + 1, values[i])).truncate())
                        .on_hover_text(&values[i]);
                }
            });
    });
}
