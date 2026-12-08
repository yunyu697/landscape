use sea_orm_migration::prelude::*;

/// 多 scope 控制面：把一个 scope 的成员（客户端源地址 CIDR）单独落表。
///
/// 不复用 `scope_ownership.scope_ref`：`scope_ref` 承担的是 app/device 归属，
/// 且被 `ux_scope_ref(scope_kind, COALESCE(scope_ref,''))` 约束为单值。
/// 成员是集合，且默认 scope 不需要成员（默认 scope 就是 LAN 剩余部分）。
///
/// `cidr` 存规范化文本（`a.b.c.d/len`），`prefixlen` 冗余出来供 LPM 重建时
/// 直接拼 key，避免每次重新解析。重叠校验在应用层做（区间重叠不是字符串相等，
/// 唯一索引只能防同一 scope 重复录入同一个前缀）。
#[derive(DeriveMigrationName)]
pub struct Migration;

const CREATE_SCOPE_CIDR: &str = r#"
CREATE TABLE scope_cidr (
  scope_id   TEXT NOT NULL,
  cidr       TEXT NOT NULL,
  prefixlen  INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (scope_id, cidr),
  CHECK (prefixlen BETWEEN 1 AND 32),
  FOREIGN KEY (scope_id) REFERENCES scope_ownership(scope_id) ON DELETE CASCADE
)
"#;

const CREATE_INDEXES: &[&str] = &["CREATE INDEX ix_scope_cidr_scope ON scope_cidr(scope_id)"];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(CREATE_SCOPE_CIDR).await?;
        for stmt in CREATE_INDEXES {
            db.execute_unprepared(stmt).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("DROP TABLE IF EXISTS scope_cidr").await?;
        Ok(())
    }
}
