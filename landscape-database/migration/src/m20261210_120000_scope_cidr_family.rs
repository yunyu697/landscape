use sea_orm_migration::prelude::*;

/// `scope_cidr` 增加 `family` 列，并把 `prefixlen` 的 CHECK 从 `1..=32` 放宽到
/// `1..=128`：v6 成员（`/64`、`/128`）塞不进 v4 的取值域，而 SQLite 不能就地
/// 改 CHECK，只能重建表。
///
/// 老行的 `family` 一律回填 `v4`——迁移前表里只可能存在 v4 前缀（这条迁移正是
/// 引入 v6 的那一步），所以回填不是猜测。
#[derive(DeriveMigrationName)]
pub struct Migration;

const CREATE_SCOPE_CIDR_TWO_FAMILIES: &str = r#"
CREATE TABLE scope_cidr_new (
  scope_id   TEXT NOT NULL,
  cidr       TEXT NOT NULL,
  prefixlen  INTEGER NOT NULL,
  family     TEXT NOT NULL DEFAULT 'v4',
  created_at INTEGER NOT NULL,
  PRIMARY KEY (scope_id, cidr),
  CHECK (prefixlen BETWEEN 1 AND 128),
  CHECK (family IN ('v4', 'v6')),
  FOREIGN KEY (scope_id) REFERENCES scope_ownership(scope_id) ON DELETE CASCADE
)
"#;

const CREATE_SCOPE_CIDR_V4_ONLY: &str = r#"
CREATE TABLE scope_cidr_old (
  scope_id   TEXT NOT NULL,
  cidr       TEXT NOT NULL,
  prefixlen  INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (scope_id, cidr),
  CHECK (prefixlen BETWEEN 1 AND 32),
  FOREIGN KEY (scope_id) REFERENCES scope_ownership(scope_id) ON DELETE CASCADE
)
"#;

const CREATE_INDEX: &str = "CREATE INDEX ix_scope_cidr_scope ON scope_cidr(scope_id)";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_SCOPE_CIDR_TWO_FAMILIES).await?;
        db.execute_unprepared(
            "INSERT INTO scope_cidr_new (scope_id, cidr, prefixlen, family, created_at)
             SELECT scope_id, cidr, prefixlen, 'v4', created_at FROM scope_cidr",
        )
        .await?;
        db.execute_unprepared("DROP TABLE scope_cidr").await?;
        db.execute_unprepared("ALTER TABLE scope_cidr_new RENAME TO scope_cidr").await?;
        db.execute_unprepared(CREATE_INDEX).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_SCOPE_CIDR_V4_ONLY).await?;
        // v6 成员在旧表里没有合法取值域：回滚时只能丢掉它们，否则整条 INSERT
        // 会撞 CHECK 而让回滚失败。
        db.execute_unprepared(
            "INSERT INTO scope_cidr_old (scope_id, cidr, prefixlen, created_at)
             SELECT scope_id, cidr, prefixlen, created_at FROM scope_cidr
             WHERE family = 'v4'",
        )
        .await?;
        db.execute_unprepared("DROP TABLE scope_cidr").await?;
        db.execute_unprepared("ALTER TABLE scope_cidr_old RENAME TO scope_cidr").await?;
        db.execute_unprepared(CREATE_INDEX).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::sea_orm::{ConnectionTrait, Database};

    #[tokio::test]
    async fn v6_member_survives_up_and_v4_row_keeps_working() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE scope_ownership (
                scope_id TEXT PRIMARY KEY
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "CREATE TABLE scope_cidr (
                scope_id   TEXT NOT NULL,
                cidr       TEXT NOT NULL,
                prefixlen  INTEGER NOT NULL,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (scope_id, cidr),
                CHECK (prefixlen BETWEEN 1 AND 32),
                FOREIGN KEY (scope_id) REFERENCES scope_ownership(scope_id) ON DELETE CASCADE
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared("INSERT INTO scope_ownership VALUES ('s1')").await.unwrap();
        db.execute_unprepared("INSERT INTO scope_cidr VALUES ('s1', '192.168.5.0/24', 24, 1)")
            .await
            .unwrap();
        db.execute_unprepared("INSERT INTO scope_cidr VALUES ('s1', 'fd00::/64', 64, 2)")
            .await
            .expect_err("an IPv6 prefix must not fit the v4-only prefix CHECK");

        Migration.up(&SchemaManager::new(&db)).await.unwrap();

        db.execute_unprepared("INSERT INTO scope_cidr VALUES ('s1', 'fd00::/64', 64, 'v6', 3)")
            .await
            .expect("the widened CHECK accepts IPv6 members");
        let rows: Vec<(String, String, i32)> = db
            .query_all(sea_orm::Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "SELECT cidr, family, prefixlen FROM scope_cidr ORDER BY cidr".to_string(),
            ))
            .await
            .unwrap()
            .iter()
            .map(|row| {
                (
                    row.try_get_by::<String, _>("cidr").unwrap(),
                    row.try_get_by::<String, _>("family").unwrap(),
                    row.try_get_by::<i32, _>("prefixlen").unwrap(),
                )
            })
            .collect();
        assert_eq!(rows.len(), 2, "the pre-migration row survives");
        assert!(
            rows.iter().any(|(cidr, family, _)| cidr == "192.168.5.0/24" && family == "v4"),
            "old rows are backfilled as v4"
        );

        Migration.down(&SchemaManager::new(&db)).await.unwrap();
        let v6_leftover: i64 = db
            .query_one(sea_orm::Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "SELECT COUNT(*) AS n FROM scope_cidr WHERE cidr = 'fd00::/64'".to_string(),
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get_by::<i64, _>("n")
            .unwrap();
        assert_eq!(v6_leftover, 0, "rollback drops v6 members instead of failing the CHECK");
    }
}
