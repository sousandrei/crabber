use sqlx::SqliteConnection;

use super::Result;
use crate::media::{Metadata, ReleaseDates};

pub(super) async fn write(db: &mut SqliteConnection, id: &str, data: &Metadata) -> Result<()> {
    let runtime = data.runtime_seconds.map(i64::from);
    let dates = &data.releases;

    sqlx::query!(
        "INSERT INTO title_metadata
            (title_id, title, original_title, original_language, synopsis, year, runtime_seconds,
             rating, poster, background, theatrical, digital, physical, aired, released)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(title_id) DO UPDATE SET
            title = excluded.title, original_title = excluded.original_title,
            original_language = excluded.original_language, synopsis = excluded.synopsis,
            year = excluded.year, runtime_seconds = excluded.runtime_seconds,
            rating = excluded.rating, poster = excluded.poster, background = excluded.background,
            theatrical = excluded.theatrical, digital = excluded.digital,
            physical = excluded.physical, aired = excluded.aired, released = excluded.released",
        id,
        data.title,
        data.original_title,
        data.original_language,
        data.synopsis,
        data.year,
        runtime,
        data.rating,
        data.poster,
        data.background,
        dates.theatrical,
        dates.digital,
        dates.physical,
        dates.aired,
        dates.released
    )
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn read(db: &mut SqliteConnection, id: &str) -> Result<Option<Metadata>> {
    let row = sqlx::query!(
        "SELECT title, original_title, original_language, synopsis, year, runtime_seconds,
                rating, poster, background, theatrical, digital, physical, aired, released
         FROM title_metadata WHERE title_id = ?",
        id
    )
    .fetch_optional(db)
    .await?;

    let Some(row) = row else { return Ok(None) };
    Ok(Some(Metadata {
        title: row.title,
        original_title: row.original_title,
        original_language: row.original_language,
        synopsis: row.synopsis,
        year: row.year.map(i32::try_from).transpose()?,
        runtime_seconds: row.runtime_seconds.map(u32::try_from).transpose()?,
        rating: row.rating,
        poster: row.poster,
        background: row.background,
        releases: ReleaseDates {
            theatrical: row.theatrical,
            digital: row.digital,
            physical: row.physical,
            aired: row.aired,
            released: row.released,
        },
    }))
}
