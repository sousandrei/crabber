use super::Database;

pub(crate) struct ActivityUnit {
    pub media_id: String,
    pub acquisition_id: String,
    pub id: String,
    pub title: String,
    pub poster: Option<String>,
    pub background: Option<String>,
    pub anime: bool,
    pub kind: String,
    pub season: Option<i64>,
    pub episode: Option<i64>,
    pub release: Option<String>,
    pub next_attempt: Option<i64>,
    pub required: Option<i64>,
    pub free: Option<i64>,
    pub jellyfin_item: Option<String>,
    pub jellyfin_delayed: bool,
    pub incomplete: Option<bool>,
    pub unavailable_matches: i64,
    pub submitted: bool,
    pub history: Option<String>,
    pub completed_at: Option<i64>,
    pub completed_download_id: Option<String>,
    pub completed_client: Option<String>,
}

impl Database {
    // A unit can have several catalog memberships. Choose one series path
    // for the display label, keeping one row per selected unit.
    pub(crate) async fn activity(&self, audience: &str) -> sqlx::Result<Vec<ActivityUnit>> {
        self.activity_for(None, Some(audience)).await
    }

    pub(crate) async fn activity_for(
        &self,
        media: Option<&str>,
        audience: Option<&str>,
    ) -> sqlx::Result<Vec<ActivityUnit>> {
        sqlx::query_as!(ActivityUnit, r#"
            WITH units AS (
                SELECT t.audience,a.title_id,a.acquisition_id, j.item_id,
                    EXISTS(SELECT 1 FROM torrent_files WHERE title_id=a.title_id)
                    OR EXISTS(SELECT 1 FROM nzb_titles WHERE title_id=a.title_id) AS submitted
                FROM acquisition_titles a
                JOIN titles t ON t.id=a.title_id AND (?3 IS NULL OR t.audience=?3)
                LEFT JOIN jellyfin_items j ON j.title_id=a.title_id
                WHERE (?1 IS NULL OR a.title_id=?1)
            ), paths AS (
                SELECT u.*,s.id AS series,
                    CASE WHEN p.kind='season' THEN parent.position WHEN p.kind='specials' THEN 0 END AS season,
                    m.position AS episode,
                    row_number() OVER (PARTITION BY u.title_id ORDER BY s.id IS NULL,s.id,p.id) AS path
                FROM units u
                LEFT JOIN memberships m ON m.member_id=u.title_id
                LEFT JOIN titles p ON p.id=m.parent_id AND p.audience=u.audience
                LEFT JOIN memberships parent ON parent.member_id=p.id AND p.kind IN ('season','specials')
                LEFT JOIN titles s ON s.id=coalesce(parent.parent_id,p.id) AND s.kind='series' AND s.audience=u.audience
                WHERE u.item_id IS NULL OR u.submitted
            )
            SELECT u.title_id AS "media_id!: String",u.acquisition_id AS "acquisition_id!: String",
                t.title_id AS "id!: String",coalesce(nullif(t.original_title,''),t.title) AS "title!: String",
                t.poster AS "poster?: String",t.background AS "background?: String",root.anime AS "anime!: bool",root.kind AS "kind!: String",
                u.season AS "season?: i64",CASE WHEN u.series IS NOT NULL THEN u.episode END AS "episode?: i64",
                coalesce(m.aired,m.digital,m.physical,m.released,m.theatrical) AS "release?: String",
                job.next_run AS "next_attempt?: i64",
                json_extract(a.progress,'$.shortage[0]') AS "required?: i64",
                json_extract(a.progress,'$.shortage[1]') AS "free?: i64",
                u.item_id AS "jellyfin_item?: String",
                json_extract(a.progress,'$.incomplete_search') AS "incomplete?: bool",
                coalesce(json_extract(a.progress,'$.unavailable_matches'),0) AS "unavailable_matches!: i64",
                u.submitted AS "submitted!: bool",
                (u.item_id IS NULL AND coalesce(checking.scheduled_at,r.completed_at) <= unixepoch()-?2
                    AND EXISTS(SELECT 1 FROM library_links WHERE title_id=u.title_id))
                    IS TRUE AS "jellyfin_delayed!: bool",
                r.completed_at AS "completed_at?: i64",
                coalesce(r.torrent_id,r.nzb_id) AS "completed_download_id?: String",
                CASE WHEN r.torrent_id IS NOT NULL THEN 'qBittorrent'
                     WHEN r.nzb_id IS NOT NULL THEN 'SABnzbd' END AS "completed_client?: String",
                CASE WHEN json_array_length(a.progress,'$.failed') > 0
                    AND row_number() OVER (PARTITION BY a.id ORDER BY u.title_id)=1
                    THEN a.progress END AS "history?: String"
            FROM paths u JOIN acquisitions a ON a.id=u.acquisition_id
            JOIN title_metadata m ON m.title_id=u.title_id
            JOIN title_metadata t ON t.title_id=coalesce(u.series,u.title_id)
            JOIN titles root ON root.id=t.title_id
            LEFT JOIN scheduled_jobs checking ON checking.kind='jellyfin_check' AND checking.scope=u.title_id
            LEFT JOIN retention_units r ON r.title_id=u.title_id
            LEFT JOIN scheduled_jobs job ON job.kind='acquisition' AND job.scope=u.acquisition_id
            WHERE u.path=1 ORDER BY u.acquisition_id,u.season,u.episode,u.title_id
        "#, media, crate::library::INDEXING_DEADLINE,audience).fetch_all(&self.pool).await
    }
}
