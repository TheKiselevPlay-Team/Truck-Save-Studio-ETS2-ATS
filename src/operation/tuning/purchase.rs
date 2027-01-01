//! Add a new owned vehicle to an existing garage. No bank or driver edits.
use super::*;

pub const OP: &str = "purchase";
const GARAGE: &str = "pGarageError";
const FORMAT: &str = "pFormat";

#[derive(Clone)]
pub struct Space {
    pub garage: String,
    pub index: usize,
}

fn spot(d: &Document, g: &Unit, trailer: bool) -> Option<usize> {
    if g.kind != "garage" || !matches!(d.find_field(g, "status"), Some("1" | "2" | "3" | "6")) {
        return None;
    }
    let trucks = d.array(g, "vehicles").ok()?;
    let drivers = d.array(g, "drivers").ok()?;
    if trucks.is_empty() || trucks.len() != drivers.len() {
        return None;
    }
    if trailer {
        return Some(d.array(g, "trailers").ok()?.len());
    }
    trucks
        .iter()
        .zip(drivers)
        .position(|(truck, driver)| *truck == "null" && driver == "null")
}

pub fn garages(target: &Save, trailer: bool) -> Vec<Space> {
    let d = &target.file.doc;
    let mut list = d
        .typed("garage")
        .filter_map(|g| {
            Some(Space {
                garage: g.id.clone(),
                index: spot(d, g, trailer)?,
            })
        })
        .collect::<Vec<_>>();
    list.sort_unstable_by(|a, b| a.garage.cmp(&b.garage));
    list
}

// New IDs are local to the recipient, even if both saves use identical source IDs.
struct CopySet<'a> {
    source: &'a Document,
    target: &'a Document,
    reserved: HashSet<&'a str>,
    ids: HashSet<String>,
    text: String,
}
impl CopySet<'_> {
    fn allocate(&mut self) -> String {
        loop {
            let n = uuid::Uuid::new_v4().as_u128();
            let id = format!(
                "_nameless.{:04x}.{:04x}.{:04x}",
                n as u16,
                (n >> 16) as u16,
                (n >> 32) as u16
            );
            if !self.reserved.contains(id.as_str())
                && self.target.find_unit(&id).is_none()
                && self.source.find_unit(&id).is_none()
                && self.ids.insert(id.clone())
            {
                return id;
            }
        }
    }
    fn field(&mut self, key: &str, val: &str) -> Result<()> {
        ensure!(
            !val.starts_with("_nameless.")
                && self.source.find_unit(val).is_none()
                && self.target.find_unit(val).is_none(),
            FORMAT
        );
        writeln!(self.text, " {key}: {val}")?;
        Ok(())
    }
    fn leaf(&mut self, u: &Unit) -> Result<String> {
        ensure!(u.span.len() <= 256 * 1024, FORMAT);
        let id = self.allocate();
        writeln!(self.text, "{} : {id} {{", u.kind)?;
        let sd = self.source;
        for (k, v) in sd.values(u) {
            self.field(k, v)?;
        }
        writeln!(self.text, "}}")?;
        ensure!(self.text.len() <= 8 << 20, FORMAT);
        Ok(id)
    }

    fn vehicle(&mut self, v: &Vehicle, definition: Option<&str>) -> Result<String> {
        let sd = self.source;
        let u = sd.find_unit(&v.id).context(FORMAT)?;
        ensure!(u.span.len() <= 1024 * 1024, FORMAT);
        let mut accessories = Vec::new();
        for part in parts(sd, v)? {
            if v.trailer && part.unit.kind == "vehicle_cargo_accessory" {
                continue;
            }
            validate(sd, &part)?;
            accessories.push(self.leaf(part.unit)?);
        }
        ensure!(!accessories.is_empty(), FORMAT);
        let id = self.allocate();
        writeln!(self.text, "{} : {id} {{", u.kind)?;
        for (key, value) in sd.values(u) {
            match key {
                "accessories" => {
                    writeln!(self.text, " accessories: {}", accessories.len())?;
                    for (i, a) in accessories.iter().enumerate() {
                        writeln!(self.text, " accessories[{i}]: {a}")?;
                    }
                }
                k if k.starts_with("accessories[") => (),
                "trailer_definition" if v.trailer => writeln!(
                    self.text,
                    " trailer_definition: {}",
                    definition.context(FORMAT)?
                )?,
                "cargo_mass"
                | "cargo_damage"
                | "odometer"
                | "odometer_float_part"
                | "integrity_odometer"
                | "integrity_odometer_float_part" => self.field(key, "0")?,
                k if k.starts_with("trip_")
                    || k.starts_with("wheels_wear[")
                    || k.starts_with("wheels_wear_unfixable[")
                    || (!k.starts_with("wheels_")
                        && (k.ends_with("_wear") || k.ends_with("_wear_unfixable"))) =>
                {
                    self.field(key, "0")?
                }
                "fuel_relative" => self.field(key, "1")?,
                "driver" | "current_job" | "assigned_driver" | "garage" | "profit_log"
                | "utilization_log" | "attached_trailer" => self.field(key, "null")?,
                _ => self.field(key, value)?,
            }
        }
        writeln!(self.text, "}}")?;
        Ok(id)
    }
}

pub fn plan(target: &Save, source: &Save, from: &str, garage: &str) -> Result<ChangePlan> {
    ensure!(
        source.game == target.game && source.version == target.version && source.supported(),
        "tMismatch"
    );
    let mut plan = target.begin(OP)?;
    track_source(&mut plan, target, source, from)?;
    let v = owned(source, from)?;
    let sd = &source.file.doc;
    let d = &target.file.doc;
    let g = d.find_unit(garage).context(GARAGE)?;
    let index = spot(d, g, v.trailer).context(GARAGE)?;
    let player = d.one("player").context(FORMAT)?;
    let (list, logs, kind, log_kind) = if v.trailer {
        (
            "trailers",
            "trailer_utilization_logs",
            "trailer",
            "trailer_utilization_log",
        )
    } else {
        ("trucks", "truck_profit_logs", "vehicle", "profit_log")
    };
    let vehicles = d.array(player, list).context(FORMAT)?;
    let history = d.array(player, logs).context(FORMAT)?;
    ensure!(history.len() == vehicles.len(), FORMAT);
    for (id, log) in vehicles.iter().zip(history) {
        ensure!(
            d.find_unit(id).is_some_and(|u| u.kind == kind)
                && d.find_unit(log).is_some_and(|u| u.kind == log_kind),
            FORMAT
        );
    }
    let mut copy = CopySet {
        source: sd,
        target: d,
        reserved: d
            .units
            .iter()
            .flat_map(|u| d.values(u))
            .filter_map(|(_, v)| v.starts_with("_nameless.").then_some(v))
            .collect(),
        ids: HashSet::new(),
        text: String::new(),
    };
    let definition = if v.trailer {
        let u = sd.find_unit(from).context(FORMAT)?;
        ensure!(
            matches!(sd.find_field(u, "slave_trailer"), None | Some("null")),
            "pChain"
        );
        let def = sd
            .find_field(u, "trailer_definition")
            .and_then(|id| sd.find_unit(id))
            .filter(|u| u.kind == "trailer_def")
            .context(FORMAT)?;
        let defs = d.array(player, "trailer_defs").context(FORMAT)?;
        ensure!(
            defs.len() == vehicles.len()
                && defs
                    .iter()
                    .all(|id| d.find_unit(id).is_some_and(|a| a.kind == "trailer_def")),
            FORMAT
        );
        Some(copy.leaf(def)?)
    } else {
        None
    };
    let id = copy.vehicle(v, definition.as_deref())?;
    let log = copy.allocate();
    writeln!(copy.text, "{log_kind} : {log} {{")?;
    if v.trailer {
        copy.text.push_str(" entries: 0\n total_driven_distance_km: 0\n total_transported_cargoes: 0\n total_transported_weight: 0\n");
    } else {
        copy.text.push_str(
            " stats_data: 0\n acc_distance_free: 0\n acc_distance_on_job: 0\n history_age: nil\n",
        );
    }
    copy.text.push_str("}\n");
    if d.serialize_sii().contains(&b'\r') {
        copy.text = copy.text.replace('\n', "\r\n");
    }
    let mut arrays = vec![
        (player, list, vec![id.as_str()]),
        (player, logs, vec![log.as_str()]),
    ];
    let slot_key = format!("vehicles[{index}]");
    if let Some(def) = &definition {
        arrays.push((player, "trailer_defs", vec![def.as_str()]));
        arrays.push((g, "trailers", vec![id.as_str()]));
    }
    let counts = arrays
        .iter()
        .map(|(owner, k, _)| Ok((d.array(owner, k)?.len() + 1).to_string()))
        .collect::<Result<Vec<_>>>()?;
    let mut changes = arrays
        .iter()
        .zip(&counts)
        .map(|((owner, k, _), count)| {
            Ok((
                owner.id.as_str(),
                *k,
                d.find_field(owner, k).context(FORMAT)?,
                count.as_str(),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    if !v.trailer {
        changes.push((g.id.as_str(), slot_key.as_str(), "null", id.as_str()));
    }
    let verified = d.edit_with_units(&changes, &arrays, &copy.text, copy.ids.len())?;
    let root = verified.find_unit(&id).context(FORMAT)?;
    ensure!(
        root.kind == kind && verified.find_unit(&log).is_some_and(|u| u.kind == log_kind),
        FORMAT
    );
    for new in &copy.ids {
        let u = verified.find_unit(new).context(FORMAT)?;
        for (_, val) in verified.values(u) {
            ensure!(
                !val.starts_with("_nameless.") || copy.ids.contains(val),
                FORMAT
            );
        }
    }
    let new_vehicle = fleet(&verified)
        .into_iter()
        .find(|x| x.id == id)
        .context(FORMAT)?;
    ensure!(
        new_vehicle.owned
            && !new_vehicle.current
            && new_vehicle.model == v.model
            && new_vehicle.garage == garage
            && new_vehicle.trailer == v.trailer,
        FORMAT
    );
    plan.change(
        root,
        "pModel",
        "—",
        &format!("{}  {}", v.model, plates::display(&v.plate)),
    );
    plan.change(g, "pGarage", "—", garage);
    if !v.trailer {
        plan.change(g, "pSlot", "—", &(index + 1).to_string());
    }
    plan.change(
        player,
        list,
        &vehicles.len().to_string(),
        &(vehicles.len() + 1).to_string(),
    );
    plan.bytes = Arc::new(verified.into_bytes());
    Ok(plan)
}
