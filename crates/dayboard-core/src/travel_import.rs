use super::*;
impl Core {
    pub(crate) fn import_travel(
        tx: &Transaction,
        bundle: &ExportBundle,
        now: DateTime<Utc>,
        summary: &mut ImportSummary,
    ) -> Result<()> {
        for x in &bundle.places {
            validate_text(&x.name, 120, "place name")?;
            validate_text(&x.address, 500, "address")?;
            if x.is_home&&x.deleted_at.is_none()&&tx.query_row("SELECT EXISTS(SELECT 1 FROM places WHERE deleted=0 AND json_extract(data,'$.is_home')=1)",[],|r|r.get::<_,bool>(0))?{
        let mut other=x.clone();other.is_home=false;
        import_row(tx,"places",&x.id,&other,false,now,summary)?;continue}
            import_row(tx, "places", &x.id, x, x.deleted_at.is_some(), now, summary)?;
        }
        for x in &bundle.departures {
            travel::validate_trip(x)?;
            validate_text(&x.title, 200, "departure title")?;
            if x.deleted_at.is_none() {
                let places: i32 = tx.query_row(
                    "SELECT count(*) FROM places WHERE deleted=0 AND id IN (?1,?2)",
                    params![x.origin_place_id, x.destination_place_id],
                    |r| r.get(0),
                )?;
                if places != 2 {
                    return Err(Error::Validation("Missing departure place".into()));
                }
            }
            import_row(
                tx,
                "departures",
                &x.id,
                x,
                x.deleted_at.is_some(),
                now,
                summary,
            )?;
        }
        for x in &bundle.travel_estimates {
            if x.origin_place_id == x.destination_place_id
                || !(1..=1440).contains(&x.duration_min)
                || x.static_duration_min
                    .is_some_and(|m| !(1..=1440).contains(&m))
            {
                return Err(Error::Validation("Invalid estimate".into()));
            }
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM travel_estimates WHERE deleted=0 AND json_extract(data,'$.origin_place_id')=?1 AND json_extract(data,'$.destination_place_id')=?2 AND json_extract(data,'$.mode')=?3)",params![x.origin_place_id,x.destination_place_id,serde_json::to_value(x.mode)?.as_str()],|r|r.get::<_,bool>(0))?{summary.skipped+=1;continue}
            import_row(
                tx,
                "travel_estimates",
                &x.id,
                x,
                x.deleted_at.is_some(),
                now,
                summary,
            )?;
        }
        for x in &bundle.reminders {
            validate_text(&x.title, 1000, "reminder")?;
            import_row(
                tx,
                "reminders",
                &x.id,
                x,
                x.deleted_at.is_some(),
                now,
                summary,
            )?;
        }
        Ok(())
    }
}
fn import_row<T: serde::Serialize>(
    tx: &Transaction,
    table: &str,
    id: &str,
    x: &T,
    deleted: bool,
    now: DateTime<Utc>,
    summary: &mut ImportSummary,
) -> Result<()> {
    if Core::insert_missing(tx, table, id, x, Some(deleted), Actor::Ui, table, now)? {
        summary.travel_records += 1
    } else {
        summary.skipped += 1
    }
    Ok(())
}
