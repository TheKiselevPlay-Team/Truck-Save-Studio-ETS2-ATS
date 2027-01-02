mod editor;
mod external;
mod locale;
mod pages;
mod scroll;
use scroll::{Choice, Dropdown, List};
mod service;
mod viewer;
use locale::{feedback, field, property, skipped};
pub mod theme;
mod tools;
mod tuning;
mod updates;
use anyhow::{Result, ensure};
use eframe::egui::*;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, mpsc},
    time::Duration,
};
use theme::*;
use truck_save_studio::{
    backup::{self, Backup, Store},
    config::{Config, Game},
    detector::{self, Scan, leaf},
    operation::{ChangePlan, Request, Save, TrailerStats, config_plan, progress},
    world::{Catalog, World},
};
const PAGES: [&str; 12] = [
    "home", "trucks", "trailers", "profile", "map", "jobs", "backups", "diag", "settings", "about",
    "viewer", "updates",
];
type Dict = HashMap<String, String>;
static RU: LazyLock<Dict> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/languages/ru.json")).unwrap_or_default()
});
static EN: LazyLock<Dict> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/languages/en.json")).unwrap_or_default()
});
type Tr = Box<dyn Fn(&str) -> &'static str>;
enum Reply {
    Restart,
    Text(viewer::Preview),
    Written(PathBuf),
    Scan(Scan, Vec<Backup>),
    Loaded(Arc<Save>, Arc<World>, usize),
    Plan(Arc<ChangePlan>),
    Donor(Arc<Save>),
    MapUnchanged,
    Saved(Box<Backup>, String, Option<String>, Option<String>),
    Converted(Box<Backup>, String, String),
    EditorOpened,
    Deleted,
    Mods(Arc<Catalog>),
    Comparison(Vec<String>),
    Export,
}
#[derive(Clone)]
enum Pending {
    Edit(Arc<ChangePlan>),
    Restore(Box<Backup>),
    UndoText(Box<Backup>, PathBuf, String),
    Trash(Box<Backup>),
    Profile(PathBuf),
}
#[derive(Default)]
struct Inputs {
    page: usize,
    p: Option<usize>,
    slot: Option<usize>,
    archives: bool,
    search: String,
    filter: usize,
    reverse: bool,
    selected: String,
    km: u32,
    garage_km: Option<(u32, u32)>,
    trailer_stats: Option<TrailerStats>,
    cargoes: String,
    delivered_kg: String,
    sync_mileage: bool,
    fuel: u8,
    plate: truck_save_studio::operation::plates::Plate,
    reveal_plate: bool,
    service: Option<&'static str>,
    permanent: bool,
    miles: bool,
    original: progress::Progress,
    tuning: tuning::Picker,
    city: String,
    translation: String,
    market: bool,
    from_city: String,
    to_city: String,
    from_country: String,
    to_country: String,
    from: String,
    to: String,
    cargo: String,
    trailer: String,
    compare: Vec<String>,
    compare_index: usize,
    validated: bool,
    all: bool,
}
pub struct Studio {
    updates: updates::Updates,
    drafts: HashMap<PathBuf, editor::Draft>,
    reader: viewer::Reader,
    c: Config,
    last: Config,
    root: PathBuf,
    scan: Scan,
    backups: Vec<Backup>,
    save: Option<Arc<Save>>,
    world: Arc<World>,
    catalog: Arc<Catalog>,
    map_names: tools::ModNames,
    i: Inputs,
    rx: Option<mpsc::Receiver<Result<Reply>>>,
    task: String,
    error: String,
    pending: Option<Pending>,
    report: String,
    show_report: bool,
    notice: String,
}
impl Studio {
    pub fn new(c: Config, root: PathBuf, ctx: &Context) -> Self {
        let mut s = Self {
            updates: Default::default(),
            drafts: Default::default(),
            reader: Default::default(),
            last: c.clone(),
            c,
            root,
            scan: Scan::default(),
            backups: vec![],
            save: None,
            world: Arc::default(),
            catalog: Arc::default(),
            map_names: Default::default(),
            i: Inputs::default(),
            rx: None,
            task: String::new(),
            error: String::new(),
            pending: None,
            report: String::new(),
            show_report: false,
            notice: String::new(),
        };
        s.refresh(ctx);
        s
    }
    fn tr(&self) -> Tr {
        let d = if self.c.language == "en" { &EN } else { &RU };
        Box::new(move |key| d.get(key).map(String::as_str).unwrap_or("?"))
    }
    fn store(&self) -> Store {
        Store {
            game: self.c.last_game,
            root: self.c.root(),
            base: self
                .c
                .backup_root
                .clone()
                .unwrap_or_else(|| self.root.join("backups")),
        }
    }
    fn start(
        &mut self,
        ctx: &Context,
        task: &str,
        work: impl FnOnce() -> Result<Reply> + Send + 'static,
    ) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.task = task.into();
        self.error.clear();
        self.notice.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = work();
            if r.is_err() {
                tracing::error!("background operation")
            }
            if tx.send(r).is_err() {
                tracing::warn!("window closed")
            }
            ctx.request_repaint();
        });
    }
    fn refresh(&mut self, ctx: &Context) {
        self.reader.clear_preview();
        self.save = None;
        self.world = Arc::default();
        self.catalog = Arc::default();
        self.map_names = Default::default();
        self.scan = Scan::default();
        self.backups.clear();
        self.i = Inputs {
            page: self.i.page,
            ..Default::default()
        };
        let c = self.c.clone();
        let store = self.store();
        self.start(ctx, "load", move || {
            truck_save_studio::geography::warm_up();
            let mut scan = detector::scan(&c);
            let (list, errors) = store
                .list_backups()
                .unwrap_or_else(|e| (vec![], vec![e.to_string()]));
            scan.errors.extend(errors);
            Ok(Reply::Scan(scan, list))
        })
    }
    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.rx else { return };
        let r = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(e) => Err(e.into()),
            Ok(r) => r,
        };
        self.rx = None;
        match r {
            Ok(Reply::Restart) => ctx.send_viewport_cmd(ViewportCommand::Close),
            Ok(Reply::Text(preview)) => {
                self.i.page = 10;
                if self.reader.show(preview) {
                    self.offer_conversion(ctx);
                }
            }
            Ok(Reply::Converted(backup, report, hash)) => {
                self.report = report;
                self.converted(ctx, *backup, hash);
            }
            Ok(Reply::EditorOpened) => {}
            Ok(Reply::Written(p)) => {
                self.reader.output = Some(p);
                self.notice = "copySaved".into();
            }
            Ok(Reply::Scan(scan, b)) => {
                self.scan = scan;
                self.backups = b
            }
            Ok(Reply::Loaded(s, w, page)) => {
                self.i.tuning.sync_recipient(&s);
                if self.map_names.mods != s.active_mods {
                    self.map_names = Default::default();
                }
                self.i.page = page;
                self.i.fuel = 100;
                self.i.original = progress::Progress::read(&s);
                self.i.filter = usize::from(
                    s.vehicles
                        .iter()
                        .any(|v| v.owned && v.trailer == (page == 2)),
                );
                if let Some(v) = s.vehicles.iter().find(|v| v.id == self.i.selected) {
                    self.select_vehicle(&s, v);
                } else {
                    self.i.selected.clear();
                }
                self.world = w;
                self.save = Some(s)
            }
            Ok(Reply::Donor(s)) => self.i.tuning.loaded(s),
            Ok(Reply::Plan(p)) => self.pending = Some(Pending::Edit(p)),
            Ok(Reply::MapUnchanged) => {
                self.clear_map_draft();
                self.notice = "nochange".into();
            }
            Ok(Reply::Saved(b, report, updated_hash, purchased)) => {
                self.reader.clear_preview();
                if let Some(hash) = updated_hash {
                    if matches!(
                        b.manifest.operation.as_str(),
                        "repair" | "fuel" | "mileage" | "trailerStats" | "plate" | "tuning"
                    ) || purchased.is_some()
                    {
                        let service = b.manifest.operation != "tuning" && purchased.is_none();
                        if let Some(save) = &self.save
                            && let Some(draft) = self.drafts.get_mut(&save.file.path)
                            && draft.hash == save.file.hash
                        {
                            draft.hash = hash;
                        }
                        self.backups.insert(0, *b);
                        let (selected, notice) = if let Some(id) = purchased {
                            self.i.tuning = Default::default();
                            (id, "pSaved")
                        } else {
                            self.i.tuning.reset_target();
                            (
                                self.i.selected.clone(),
                                if service { "serviceSaved" } else { "tSaved" },
                            )
                        };
                        self.load_target(ctx);
                        self.i.selected = selected;
                        self.notice = notice.into();
                    } else {
                        let map = b.manifest.operation == "mapEdit";
                        self.finish_draft(map, hash);
                        self.i.page = if map { 4 } else { 3 };
                        self.backups.insert(0, *b);
                        self.load_slot(ctx, self.i.page);
                        self.notice = if map { "mapSaved" } else { "profileSaved" }.into();
                    }
                } else {
                    self.i.page = 6;
                    self.refresh(ctx);
                    self.notice = b.manifest.operation.clone();
                }
                self.report = report;
                self.show_report = true;
            }
            Ok(Reply::Deleted) => self.refresh(ctx),
            Ok(Reply::Mods(c)) => {
                self.catalog = c;
                self.map_names.geo.get_mut().clear();
                self.map_names.approximate.get_mut().clear();
                self.notice = "done".into()
            }
            Ok(Reply::Comparison(rows)) => self.i.compare = rows,
            Ok(Reply::Export) => self.notice = "done".into(),
            Err(e) => {
                self.error = format!("{e:#}");
                if !self.show_report && !matches!(self.task.as_str(), "openEditor" | "showFile") {
                    self.report = serde_json::json!({"error":self.error}).to_string()
                }
            }
        }
    }
    fn open(&mut self, p: &Path) {
        if !p.is_dir() {
            self.error = p.display().to_string();
            return;
        }
        if let Err(e) = std::process::Command::new("explorer.exe").arg(p).spawn() {
            self.error = e.to_string()
        }
    }
    fn request(&mut self, ctx: &Context, ids: Vec<String>, r: Request) {
        if let Some(s) = self.save.clone() {
            self.start(ctx, "preview", move || {
                Ok(Reply::Plan(Arc::new(s.plan(&ids, r)?)))
            })
        }
    }
    fn confirm(&mut self, ctx: &Context, pending: Pending) {
        let store = self.store();
        self.start(ctx, "apply", move || {
            let (b, edit) = match pending {
                Pending::Edit(p) => (p.apply(&store)?, Some(p)),
                Pending::Profile(p) => (store.profile_backup(&p)?, None),
                Pending::Restore(b) => (store.restore_backup(&b)?, None),
                Pending::UndoText(b, path, hash) => (store.undo_game_text(&b, &path, &hash)?, None),
                Pending::Trash(b) => {
                    store.delete_backup(&b)?;
                    return Ok(Reply::Deleted);
                }
            };
            let report = serde_json::to_string_pretty(
                &serde_json::json!({"backup":b.dir,"manifest":b.manifest,"plan":edit.as_deref()}),
            )?;
            if let Some(plan) = &edit
                && plan.operation_name == truck_save_studio::operation::text::OPERATION
            {
                return Ok(Reply::Converted(
                    Box::new(b),
                    report,
                    backup::digest(plan.preview()),
                ));
            }
            let purchased = edit
                .as_ref()
                .filter(|p| p.operation_name == "purchase")
                .and_then(|p| p.changes.first())
                .map(|c| c.object_id.clone());
            let hash = edit
                .filter(|p| {
                    matches!(
                        p.operation_name.as_str(),
                        "profileEdit"
                            | "mapEdit"
                            | "tuning"
                            | "purchase"
                            | "plate"
                            | "repair"
                            | "fuel"
                            | "mileage"
                            | "trailerStats"
                    )
                })
                .map(|p| backup::digest(p.preview()));
            Ok(Reply::Saved(Box::new(b), report, hash, purchased))
        })
    }
    fn dialogs(&mut self, ctx: &Context) {
        let t = self.tr();
        if let Some(p) = self.pending.clone() {
            Modal::new(Id::new("confirm")).show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 100.).min(640.));
                ui.heading(t("preview"));
                ui.separator();
                let mut btn = t("backup").to_owned();
                ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() * 0.55)
                    .show_list(ui, |ui| {
                        match &p {
                            Pending::Edit(plan) => {
                                btn = match plan.operation_name.as_str() {
                                    "purchase" => t("pPreview").to_owned(),
                                    "tuning" => t("tPreview").to_owned(),
                                    _ => format!("{} • {}", t("apply"), t(&plan.operation_name)),
                                };
                                ui.strong(t(&plan.operation_name));
                                if let Some((path, vehicle)) = &plan.tuning_source {
                                    ui.strong(t("tDonor"));
                                    ui.label(self.tuning_label(path, vehicle))
                                        .on_hover_text(path.display().to_string());
                                    ui.strong(t("tTarget"));
                                    if plan.operation_name == "purchase" {
                                        ui.label(self.tuning_label(&plan.path, ""));
                                        ui.weak(t("pDetails"));
                                    } else if let Some(c) = plan.changes.first() {
                                        ui.label(self.tuning_label(&plan.path, &c.object_id));
                                    }
                                }
                                ui.label(plan.path.display().to_string());
                                if let Some(path) = &plan.map_source {
                                    label(ui, t("roadsFrom"), path.display());
                                }
                                for v in &plan.warnings {
                                    ui.colored_label(
                                        ui.visuals().warn_fg_color,
                                        format!("!  {}", t(v)),
                                    );
                                }
                                for c in &plan.changes {
                                    ui.label(format!(
                                        "{}  /  {}",
                                        c.object_id,
                                        field(&t, &c.field)
                                    ))
                                    .on_hover_text(&c.field);
                                    if c.field == "pGarage" {
                                        ui.strong(self.garage_name(&c.new_value));
                                        continue;
                                    }
                                    if plan.operation_name == "tuning" {
                                        ui.push_id(&c.field, |ui| {
                                            ui.collapsing(
                                                format!(
                                                    "{}  {} → {}",
                                                    t("tParts"),
                                                    c.old_value.lines().count(),
                                                    c.new_value.lines().count()
                                                ),
                                                |ui| {
                                                    ui.weak(t("tBefore"));
                                                    ui.monospace(&c.old_value);
                                                    ui.weak(t("tAfter"));
                                                    ui.monospace(&c.new_value);
                                                },
                                            );
                                        });
                                        continue;
                                    }
                                    let mut values = format!(
                                        "{}  →  {}",
                                        locale::value(&t, &c.field, &c.old_value),
                                        locale::value(&t, &c.field, &c.new_value)
                                    );
                                    if matches!(
                                        c.field.as_str(),
                                        "discovered_items" | "discovered_roads" | "visited_cities"
                                    ) && let (Ok(old), Ok(new)) =
                                        (c.old_value.parse::<usize>(), c.new_value.parse::<usize>())
                                        && new > old
                                    {
                                        values.push_str(&format!("   (+{})", new - old));
                                    }
                                    ui.monospace(values).on_hover_text(format!(
                                        "{} → {}",
                                        c.old_value, c.new_value
                                    ));
                                    if c.field == "visited_cities" && !plan.added_cities.is_empty()
                                    {
                                        ui.collapsing(t("cities"), |ui| {
                                            ui.label(
                                                plan.added_cities
                                                    .iter()
                                                    .map(|id| self.city_name(id))
                                                    .collect::<Vec<_>>()
                                                    .join(", "),
                                            );
                                        });
                                    }
                                    if c.field == "experience_points"
                                        && let (Ok(a), Ok(b)) =
                                            (c.old_value.parse(), c.new_value.parse())
                                    {
                                        label(
                                            ui,
                                            t("standardLevel"),
                                            format!(
                                                "{} → {}",
                                                progress::level_for(plan.game, a),
                                                progress::level_for(plan.game, b)
                                            ),
                                        );
                                    }
                                    if c.field == "adr"
                                        && let (Ok(a), Ok(b)) =
                                            (c.old_value.parse::<u32>(), c.new_value.parse::<u32>())
                                    {
                                        for (i, key) in progress::ADR.iter().enumerate() {
                                            if (a ^ b) & (1 << i) != 0 {
                                                ui.label(format!(
                                                    "{}  {}",
                                                    if b & (1 << i) == 0 { "−" } else { "+" },
                                                    t(key)
                                                ));
                                            }
                                        }
                                    }
                                }
                                for s in &plan.skipped {
                                    label(ui, t("skipped"), skipped(&t, s));
                                }
                            }
                            Pending::Profile(path) => {
                                ui.label(path.display().to_string());
                                ui.label(t("offline"));
                            }
                            Pending::Restore(b) | Pending::UndoText(b, ..) | Pending::Trash(b) => {
                                let restore = !matches!(p, Pending::Trash(_));
                                btn = t(if restore { "restore" } else { "trash" }).into();
                                ui.label(b.dir.display().to_string());
                                ui.label(t(if restore { "offline" } else { "trashnote" }));
                                ui.label(b.manifest.root.display().to_string());
                                for f in &b.manifest.files {
                                    ui.label(f.path.display().to_string());
                                }
                            }
                        }
                        label(ui, t("root"), self.store().base.display());
                    });
                if let Pending::Edit(plan) = &p
                    && plan.operation_name == truck_save_studio::operation::text::OPERATION
                {
                    self.reader.after.choose(ui, &t);
                    btn = t("confirmText").into();
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(t("cancel")).clicked() {
                        self.reader.after = Default::default();
                        self.pending = None
                    }
                    if primary(ui, btn) {
                        self.pending = None;
                        self.confirm(ctx, p);
                    }
                });
            });
        } else if self.show_report && self.rx.is_none() {
            Modal::new(Id::new("report")).show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 100.).min(680.));
                ui.heading(t("report"));
                ScrollArea::vertical()
                    .max_height(ctx.screen_rect().height() * 0.6)
                    .show_list(ui, |ui| {
                        if let Ok(report) = serde_json::from_str::<serde_json::Value>(&self.report)
                        {
                            if let Some(backup) = report["backup"].as_str() {
                                label(ui, t("backups"), backup);
                            }
                            if let Some(changes) = report["plan"]["changes"].as_array() {
                                for change in changes {
                                    ui.strong(format!(
                                        "{}  /  {}",
                                        change["object_id"].as_str().unwrap_or_default(),
                                        field(&t, change["field"].as_str().unwrap_or_default())
                                    ));
                                    for (key, id) in [("old", "old_value"), ("new", "new_value")] {
                                        label(
                                            ui,
                                            t(key),
                                            locale::value(
                                                &t,
                                                change["field"].as_str().unwrap_or_default(),
                                                change[id].as_str().unwrap_or_default(),
                                            ),
                                        );
                                    }
                                }
                            }
                            if let Some(items) = report["plan"]["skipped"].as_array() {
                                for item in items.iter().filter_map(serde_json::Value::as_str) {
                                    label(ui, t("skipped"), skipped(&t, item));
                                }
                            }
                            if let Some(err) = report["error"].as_str() {
                                ui.label(feedback(&t, err)).on_hover_text(err);
                            }
                        }
                        ui.collapsing("JSON", |ui| {
                            ui.monospace(&self.report);
                        });
                    });
                ui.horizontal(|ui| {
                    if ui.button(t("close")).clicked() {
                        self.show_report = false
                    }
                    if primary(ui, t("export"))
                        && let Some(path) = rfd::FileDialog::new()
                            .set_file_name("report.json")
                            .save_file()
                    {
                        let text = self.report.clone();
                        self.show_report = false;
                        self.start(ctx, "export", move || {
                            use std::io::Write;
                            let mut f = std::fs::File::create_new(path)?;
                            f.write_all(text.as_bytes())?;
                            Ok(Reply::Export)
                        })
                    }
                });
            });
        }
    }
    fn nav(&mut self, ctx: &Context) {
        let t = self.tr();
        let small = self.c.sidebar_collapsed || ctx.screen_rect().width() < 980.;
        SidePanel::left("nav")
            .exact_width(if small { 66. } else { 216. })
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(12),
            )
            .show(ctx, |ui| {
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    logo(ui);
                    if !small {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Truck Save").size(18.).strong());
                            ui.label(RichText::new("S T U D I O").size(10.).color(accent(ui)));
                        });
                    }
                });
                ui.add_space(12.);
                ScrollArea::vertical().show_list(ui, |ui| {
                    for i in [0, 10, 1, 2, 3, 4, 5, 6, 7, 8, updates::PAGE, 9] {
                        let key = PAGES[i];
                        if i == 0 || i == 6 {
                            ui.add_space(5.);
                            if !small {
                                ui.label(
                                    RichText::new(t(if i == 0 { "studio" } else { "service" }))
                                        .size(11.)
                                        .weak(),
                                );
                            } else {
                                ui.separator();
                            }
                        }
                        let (r, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                        let selected = self.i.page == i;
                        if selected || response.hovered() || response.has_focus() {
                            ui.painter().rect_filled(
                                r,
                                7,
                                if selected {
                                    ui.visuals().selection.bg_fill
                                } else {
                                    ui.visuals().widgets.hovered.weak_bg_fill
                                },
                            );
                        }
                        let color = if selected {
                            ui.visuals().selection.stroke.color
                        } else {
                            ui.visuals().text_color()
                        };
                        symbol(ui, i, r.left_center() + vec2(20., 0.), color);
                        if i == updates::PAGE && self.updates.available().is_some() {
                            ui.painter().circle_filled(
                                r.right_top() + vec2(-7., 8.),
                                4.,
                                accent(ui),
                            );
                        }
                        if !small {
                            ui.painter().text(
                                r.left_center() + vec2(40., 0.),
                                Align2::LEFT_CENTER,
                                t(key),
                                FontId::proportional(15.),
                                color,
                            );
                        }
                        if response.on_hover_text(t(key)).clicked() {
                            if i == 1 || i == 2 {
                                self.i.tuning.reset_vehicles();
                                if i == 2 && self.i.service == Some("refuel") {
                                    self.i.service = Some("repair");
                                }
                                self.i.filter = usize::from(self.save.as_ref().is_some_and(|s| {
                                    s.vehicles.iter().any(|v| v.owned && v.trailer == (i == 2))
                                }));
                            }
                            self.i.page = i;
                            self.notice.clear();
                            self.i.search.clear();
                            self.i.all = false;
                            self.i.selected.clear();
                            self.error.clear()
                        }
                    }
                    if ui.button(if small { "»" } else { "«" }).clicked() {
                        self.c.sidebar_collapsed = !self.c.sidebar_collapsed
                    }
                });
            });
    }
    fn body(&mut self, ui: &mut Ui) {
        let t = self.tr();
        ui.heading(t(PAGES[self.i.page]));
        ui.add_space(7.);
        match self.i.page {
            0 => self.selection(ui),
            3 | 4 if self.save.is_none() => self.slot_picker(ui),
            5 if self.save.is_none() => {
                card(ui, |ui| {
                    ui.label(t("select"));
                    if primary(ui, t("home")) {
                        self.i.page = 0
                    }
                });
            }
            1 | 2 => self.fleet_page(ui),
            3 => self.profile(ui),
            4 => self.map(ui),
            5 => self.jobs(ui),
            6 => self.backups(ui),
            7 => self.diagnostics(ui),
            8 => self.settings(ui),
            10 => self.viewer(ui),
            updates::PAGE => self.update_page(ui),
            _ => card(ui, |ui| {
                logo(ui);
                ui.heading("Truck Save Studio");
                ui.label(env!("CARGO_PKG_VERSION"));
                ui.label(t("abouttext"));
                ui.label("Rust  •  egui  •  MIT");
                if ui.button(t("updates")).clicked() {
                    self.i.page = updates::PAGE;
                }
                ui.separator();
                ui.label("SII_Decrypt 1.5.3  © 2016–2023 František Milt");
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(t("decoderSource"), "https://github.com/TheLazyTomcat/SII_Decrypt/tree/d1cd7921d4667de895288c7227c58df43b63bd21");
                    ui.hyperlink_to("Mozilla Public License 2.0", "https://www.mozilla.org/MPL/2.0/");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(t("geoCredit"), "https://www.geonames.org/export/");
                    ui.hyperlink_to("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/");
                });
            }),
        }
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        self.updates.poll(ctx);
        self.handle_files(ctx);
        theme::apply(ctx, self.c.theme == "dark", self.c.density == "compact");
        let t = self.tr();
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.rx.is_some() {
                    ui.spinner();
                    ui.label(t(&self.task));
                } else if self.scan.running {
                    ui.colored_label(ui.visuals().warn_fg_color, t("running"));
                } else {
                    let (r, _) = ui.allocate_exact_size(vec2(10., 14.), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, accent(ui));
                    let mode = if self.pending.is_some() {
                        "preview"
                    } else if (1..=4).contains(&self.i.page)
                        && self.save.as_ref().is_some_and(|s| s.supported())
                    {
                        "canEdit"
                    } else if self.i.page == 10 && self.reader.input.is_some() {
                        "viewOnly"
                    } else {
                        "ready"
                    };
                    ui.colored_label(accent(ui), t(mode))
                        .on_hover_text(t(if mode == "viewOnly" {
                            "sourceSafe"
                        } else {
                            "modeHint"
                        }));
                }
                ui.separator();
                ui.weak(format!("{}  {}", t("backups"), self.backups.len()));
                if !self.report.is_empty() && ui.button(t("report")).clicked() {
                    self.show_report = true
                }
                if !self.error.is_empty() {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("{} • {}", t("error"), feedback(&t, &self.error)),
                    )
                    .on_hover_text(&self.error);
                } else if !self.notice.is_empty() {
                    ui.label(t(&self.notice));
                } else if ctx.screen_rect().width() > 850. {
                    ui.weak(t("safety"));
                }
            });
        });
        self.nav(ctx);
        TopBottomPanel::top("bar")
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(Margin::symmetric(20, 13)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for g in [Game::Ets2, Game::Ats] {
                        if ui
                            .selectable_label(
                                self.c.last_game == g,
                                RichText::new(g.short()).strong(),
                            )
                            .clicked()
                            && self.c.last_game != g
                        {
                            self.c.last_game = g;
                            if !matches!(self.i.page, 1..=4 | 10 | updates::PAGE) {
                                self.i.page = 0;
                            }
                            self.refresh(ctx)
                        }
                    }
                    ui.separator();
                    let name = self
                        .i
                        .p
                        .and_then(|p| self.scan.profiles.get(p))
                        .map(|p| {
                            format!(
                                "{}   /   {}",
                                p.name,
                                self.i
                                    .slot
                                    .and_then(|s| p.slots.get(s))
                                    .map(|v| leaf(&v.path))
                                    .unwrap_or_else(|| "—".into())
                            )
                        })
                        .unwrap_or_else(|| self.c.last_game.name().into());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let lang = if self.c.language == "en" { "ru" } else { "en" };
                        if ui
                            .button(lang.to_uppercase())
                            .on_hover_text(t("language"))
                            .clicked()
                        {
                            self.c.language = lang.into();
                            self.i.translation.clear();
                            ctx.request_discard("language");
                        }
                        if self.i.page == 10 && self.reader.input.is_some() {
                            if ui.button(t("reload")).clicked()
                                && let Some(p) = self.reader.input.clone()
                            {
                                self.preview_file(ctx, p)
                            }
                        } else if self.i.page != updates::PAGE
                            && ui.button(format!("↻  {}", t("refresh"))).clicked()
                        {
                            self.refresh(ctx)
                        }
                        if let Some(release) = self.updates.available()
                            && ui
                                .button(
                                    RichText::new(format!("↓  v{}", release.version()))
                                        .strong()
                                        .color(accent(ui)),
                                )
                                .on_hover_text(t("updateAvailable"))
                                .clicked()
                        {
                            self.i.page = updates::PAGE;
                        }
                        ui.add(Label::new(name).truncate());
                    });
                });
            });
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.extreme_bg_color)
                    .inner_margin(22),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt(self.i.page)
                    .auto_shrink([false, false])
                    .show_list(ui, |ui| {
                        self.body(ui);
                    });
            });
        self.dialogs(ctx);
        if self.rx.is_some() {
            Modal::new(Id::new("busy")).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t(&self.task));
                });
            });
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose)
            }
        }
        if let Some(size) = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()))
            && size.x >= 650.
            && size.y >= 470.
        {
            self.c.window_size = [size.x, size.y];
        }
        if self.c != self.last {
            if let Err(e) = self.c.save(&self.root.join("data/settings.json")) {
                self.error = e.to_string()
            }
            self.last = self.c.clone();
        }
    }
}
#[cfg(test)]
mod tests;
