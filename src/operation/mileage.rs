use super::*;

pub(super) struct TruckLog<'a> {
    log: &'a Unit,
    free: &'a str,
    jobs: &'a str,
    recent: u32,
    total: u32,
}

impl<'a> TruckLog<'a> {
    // The player's truck and profit log arrays are paired by index, not by garage order.
    pub(super) fn read(
        d: &'a Document,
        player: &'a Unit,
        trucks: &[&str],
        id: &str,
    ) -> Option<Self> {
        let logs = d.array(player, "truck_profit_logs").ok()?;
        let index = trucks.iter().position(|&truck| truck == id)?;
        if trucks.len() != logs.len()
            || trucks.iter().filter(|&&truck| truck == id).count() != 1
            || logs.iter().filter(|&&log| log == logs[index]).count() != 1
        {
            return None;
        }
        let log = d
            .find_unit(logs[index])
            .filter(|u| u.kind == "profit_log")?;
        let free = d.find_field(log, "acc_distance_free")?;
        let jobs = d.find_field(log, "acc_distance_on_job")?;
        let mut seen = HashSet::new();
        let mut recent = 0u32;
        for entry in d.array(log, "stats_data").ok()? {
            let u = d.find_unit(entry)?;
            if u.kind != "profit_log_entry" || !seen.insert(entry) {
                return None;
            }
            recent = recent.checked_add(d.find_field(u, "distance")?.parse().ok()?)?;
        }
        let total = recent
            .checked_add(free.parse().ok()?)?
            .checked_add(jobs.parse().ok()?)?;
        Some(Self {
            log,
            free,
            jobs,
            recent,
            total,
        })
    }

    pub(super) fn sync(&self, plan: &mut ChangePlan, km: u32) -> Result<()> {
        // Recent entries roll into the accumulated counters. Never rewrite individual trips.
        let accumulated = km.checked_sub(self.recent).context("garageRecent")?;
        let jobs = self.jobs.parse::<u32>()?.min(accumulated);
        plan.change(
            self.log,
            "acc_distance_free",
            self.free,
            &(accumulated - jobs).to_string(),
        );
        plan.change(
            self.log,
            "acc_distance_on_job",
            self.jobs,
            &jobs.to_string(),
        );
        Ok(())
    }
}

impl Save {
    /// Estimated fleet mileage and the minimum preserving recent trip entries, in km.
    pub fn garage_mileage(&self, id: &str) -> Option<(u32, u32)> {
        let d = &self.file.doc;
        let player = d.one("player")?;
        let trucks = d.array(player, "trucks").ok()?;
        let log = TruckLog::read(d, player, &trucks, id)?;
        Some((log.total, log.recent))
    }
}
