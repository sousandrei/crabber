use super::{Client, Deserialize, Error, Value, valid};

#[derive(Clone, Deserialize, Debug)]
pub struct Slot {
    pub nzo_id: String,
    #[serde(default, alias = "filename")]
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub storage: String,
    #[serde(default)]
    pub fail_message: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub mb: String,
    #[serde(default)]
    pub mbleft: String,
    #[serde(default)]
    pub timeleft: String,
}

pub enum Observation {
    Queue(Slot),
    History(Slot, u64),
    Unchanged,
    Missing,
}

fn find(page: &Value, id: Option<&str>, name: &str) -> Result<Option<Slot>, Error> {
    let mut matched = None;
    for entry in page["slots"].as_array().ok_or(Error::Invalid)? {
        let slot: Slot = serde_json::from_value(entry.clone()).map_err(|_| Error::Invalid)?;
        if id.map_or_else(|| slot.name == name, |target| target == slot.nzo_id) {
            if !valid(&slot.nzo_id) {
                return Err(Error::Invalid);
            }
            if matched.replace(slot).is_some() {
                return Err(Error::Ambiguous);
            }
        }
    }
    Ok(matched)
}

impl Client {
    /// Use the unique submission name only while recovering a lost response.
    /// # Errors
    /// Fails for ambiguous or malformed results and client outages.
    pub async fn observe(
        &self,
        id: Option<&str>,
        name: &str,
        counter: Option<u64>,
    ) -> Result<Observation, Error> {
        if id.is_some_and(|s| !valid(s)) || name.is_empty() {
            return Err(Error::Invalid);
        }
        let filter = id.map_or(("search", name), |id| ("nzo_ids", id));
        let queue = self.request("queue", &[filter]).await?;
        let active = find(&queue["queue"], id, name)?;
        if id.is_some()
            && let Some(mut slot) = active.clone()
        {
            if queue["queue"]["paused"] == true {
                slot.status = "Paused".into();
            }
            return Ok(Observation::Queue(slot));
        }

        let mut fields = vec![filter];
        let stamp = counter.unwrap_or_default().to_string();
        if counter.is_some() {
            fields.push(("last_history_update", &stamp));
        }
        let result = self.request("history", &fields).await?;
        let history = &result["history"];
        if history == false && counter.is_some() {
            return Ok(Observation::Unchanged);
        }
        let previous = find(history, id, name)?;
        match (active, previous) {
            (Some(a), Some(b)) if a.nzo_id != b.nzo_id => Err(Error::Ambiguous),
            (_, Some(slot)) => Ok(Observation::History(
                slot,
                history["last_history_update"]
                    .as_u64()
                    .ok_or(Error::Invalid)?,
            )),
            (Some(slot), None) => Ok(Observation::Queue(slot)),
            _ => Ok(Observation::Missing),
        }
    }
}
