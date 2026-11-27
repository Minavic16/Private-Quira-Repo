use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    str::FromStr,
    time::Duration,
};

use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod, Runtime};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio_postgres::Config as PgConfig;
use tokio_postgres_rustls::MakeRustlsConnect;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("invalid DATABASE_URL: {source}")]
    Config {
        #[source]
        source: tokio_postgres::Error,
    },
    #[error("failed to build the database connection pool: {0}")]
    Build(#[from] deadpool_postgres::BuildError),
    #[error("database connection failed: {0}")]
    Pool(#[from] deadpool_postgres::PoolError),
    #[error("database query failed: {0}")]
    Query(#[from] tokio_postgres::Error),
}

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error("could not read migrations directory {path}: {source}")]
    ReadDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not read migration {path}: {source}")]
    ReadFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("no .sql migrations found in {0}")]
    Empty(PathBuf),
    #[error("duplicate migration version: {0}")]
    Duplicate(String),
    #[error("migration {0} has changed after being applied")]
    ChecksumMismatch(String),
    #[error("database error while applying migrations: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("database connection failed while applying migrations: {0}")]
    Pool(#[from] deadpool_postgres::PoolError),
}

#[derive(Debug)]
struct Migration {
    version: String,
    checksum: String,
    sql: String,
}

/// Builds a TLS-enabled PostgreSQL pool and verifies that one connection can be
/// established before returning. Readiness remains a separate runtime check.
pub async fn connect(database_url: &str, max_connections: u32) -> Result<Pool, DbError> {
    let pg_config =
        PgConfig::from_str(database_url).map_err(|source| DbError::Config { source })?;

    // A process-wide crypto provider is required by rustls 0.23.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let tls = MakeRustlsConnect::with_webpki_roots();
    let manager = Manager::from_config(
        pg_config,
        tls,
        ManagerConfig {
            recycling_method: RecyclingMethod::Fast,
        },
    );

    let pool = Pool::builder(manager)
        .runtime(Runtime::Tokio1)
        .max_size(max_connections as usize)
        .wait_timeout(Some(Duration::from_secs(5)))
        .build()?;

    // Fail startup on an unreachable database rather than serving a process
    // that can only ever fail readiness.
    let _ = pool.get().await?;
    Ok(pool)
}

pub async fn ping(pool: &Pool) -> Result<(), DbError> {
    let client = pool.get().await?;
    client.query_one("SELECT 1", &[]).await?;
    Ok(())
}

/// Applies ordered SQL migrations and records their checksums. Older migration
/// files are immutable; changing one after application is an error.
pub async fn run_migrations(pool: &Pool, directory: &Path) -> Result<usize, MigrationError> {
    let migrations = load_migrations(directory)?;
    let mut client = pool.get().await?;
    let transaction = client.transaction().await?;

    // Serialize migration runners across processes.
    transaction
        .execute("SELECT pg_advisory_xact_lock($1)", &[&0x0051_5549_5241_i64])
        .await?;

    transaction
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS quira_migrations (
                version TEXT PRIMARY KEY,
                checksum TEXT NOT NULL,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT now()
            )",
        )
        .await?;

    let rows = transaction
        .query("SELECT version, checksum FROM quira_migrations", &[])
        .await?;
    let applied: HashMap<String, String> = rows
        .into_iter()
        .map(|row| (row.get(0), row.get(1)))
        .collect();

    let mut applied_count = 0;
    for migration in migrations {
        if let Some(checksum) = applied.get(&migration.version) {
            if checksum != &migration.checksum {
                return Err(MigrationError::ChecksumMismatch(migration.version));
            }
            continue;
        }

        transaction.batch_execute(&migration.sql).await?;
        transaction
            .execute(
                "INSERT INTO quira_migrations (version, checksum) VALUES ($1, $2)",
                &[&migration.version, &migration.checksum],
            )
            .await?;
        applied_count += 1;
    }

    transaction.commit().await?;
    Ok(applied_count)
}

fn load_migrations(directory: &Path) -> Result<Vec<Migration>, MigrationError> {
    let entries = fs::read_dir(directory).map_err(|source| MigrationError::ReadDirectory {
        path: directory.to_owned(),
        source,
    })?;

    let mut migrations = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|source| MigrationError::ReadDirectory {
                path: directory.to_owned(),
                source,
            })?
            .path();

        if path.extension().and_then(|extension| extension.to_str()) != Some("sql") {
            continue;
        }

        let version = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .filter(|stem| !stem.is_empty())
            .ok_or_else(|| MigrationError::ReadFile {
                path: path.clone(),
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "migration file name has no usable version",
                ),
            })?
            .to_owned();

        let sql = fs::read_to_string(&path).map_err(|source| MigrationError::ReadFile {
            path: path.clone(),
            source,
        })?;
        let digest = Sha256::digest(sql.as_bytes());
        let checksum = digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();

        migrations.push(Migration {
            version,
            checksum,
            sql,
        });
    }

    migrations.sort_by(|left, right| left.version.cmp(&right.version));

    for pair in migrations.windows(2) {
        if pair[0].version == pair[1].version {
            return Err(MigrationError::Duplicate(pair[0].version.clone()));
        }
    }

    if migrations.is_empty() {
        return Err(MigrationError::Empty(directory.to_owned()));
    }

    Ok(migrations)
}

#[cfg(test)]
mod tests {
    use super::{MigrationError, load_migrations};
    use std::{
        fs,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            let suffix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock should be after epoch")
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("quira-migrations-{}-{suffix}", std::process::id()));
            fs::create_dir_all(&path).expect("temporary directory should be created");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn migrations_are_ordered_and_checksummed() {
        let directory = TempDirectory::new();
        fs::write(directory.path().join("0002_second.sql"), "SELECT 2;")
            .expect("fixture should write");
        fs::write(directory.path().join("0001_first.sql"), "SELECT 1;")
            .expect("fixture should write");
        fs::write(directory.path().join("README.md"), "ignored").expect("fixture should write");

        let migrations = load_migrations(directory.path()).expect("migrations should load");

        assert_eq!(migrations.len(), 2);
        assert_eq!(migrations[0].version, "0001_first");
        assert_eq!(migrations[1].version, "0002_second");
        assert_eq!(migrations[0].checksum.len(), 64);
    }

    #[test]
    fn unreadable_sql_entries_are_rejected() {
        let directory = TempDirectory::new();
        fs::create_dir(directory.path().join("0001_broken.sql"))
            .expect("directory fixture should be created");

        assert!(matches!(
            load_migrations(directory.path()),
            Err(MigrationError::ReadFile { .. })
        ));
    }

    #[test]
    fn empty_directories_are_rejected() {
        let directory = TempDirectory::new();

        assert!(matches!(
            load_migrations(directory.path()),
            Err(MigrationError::Empty(_))
        ));
    }
}
