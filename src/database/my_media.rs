use super::Database;

pub(crate) struct Entry {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub year: Option<i64>,
    pub rating: Option<f64>,
    pub poster: bool,
    pub background: bool,
    pub following: bool,
    pub available: i64,
    pub units: String,
}

impl Database {
    // Follow at most two edges (episode -> season -> series). Movies remain
    // independent even when they are also members of a franchise.
    pub(crate) async fn library_page(&self, after: &str, kind: &str) -> sqlx::Result<Vec<Entry>> {
        sqlx::query_as!(Entry,r#"
            WITH roots AS (
                SELECT a.title_id AS unit, coalesce(min(series.id),a.title_id) AS root
                FROM acquisition_titles a
                JOIN titles t ON t.id=a.title_id AND t.audience='general'
                LEFT JOIN memberships m ON m.member_id=t.id AND t.kind IN ('episode','special')
                LEFT JOIN titles parent ON parent.id=m.parent_id AND parent.audience='general'
                LEFT JOIN memberships season ON season.member_id=parent.id AND parent.kind IN ('season','specials')
                LEFT JOIN titles series ON series.id=coalesce(season.parent_id,parent.id)
                    AND series.kind='series' AND series.audience='general'
                GROUP BY a.title_id
                UNION ALL
                SELECT NULL,series_id FROM collection_selections
            )
            SELECT t.id AS "id!: String",t.kind AS "kind!: String",coalesce(nullif(m.original_title,''),m.title) AS "name!: String",
                m.year AS "year?: i64",m.rating AS "rating?: f64",m.poster IS NOT NULL AS "poster!: bool",
                m.background IS NOT NULL AS "background!: bool",
                max(r.unit IS NULL) AS "following!: bool",count(j.item_id) AS "available!: i64",
                json_group_array(r.unit) FILTER (WHERE r.unit IS NOT NULL) AS "units!: String"
            FROM roots r JOIN titles t ON t.id=r.root JOIN title_metadata m ON m.title_id=t.id
            LEFT JOIN jellyfin_items j ON j.title_id=r.unit
            WHERE t.audience='general' AND t.id>?1 AND (?2='' OR t.kind=?2)
            GROUP BY t.id ORDER BY t.id LIMIT 49"#,after,kind)
        .fetch_all(&self.pool).await
    }
}
