//! `quira-content` — Git-backed authoring and controlled release CLI.
//!
//! The CLI uses the same canonical contract, validator, lifecycle and service
//! as any future staff API. It never writes learner records and does not expose
//! a network endpoint.

use std::{
    collections::{HashMap, HashSet},
    env,
    process::{Command, ExitCode},
};

use serde::{Deserialize, Serialize};
use serde_json::json;

use quira_api::{
    config::Config,
    content::{
        ContentRepository, ContentService, DeliveryScope, ReleaseRequest, RollbackRequest,
        actor_role_from_str, now_rfc3339,
    },
    db,
    domain::content::{
        CONTENT_DELIVERY_SCHEMA_VERSION, CatalogSnapshot, ContentActor, ContentPackage,
        ValidationReport, diff_packages, validate_package,
    },
    repository::content::PostgresContentRepository,
};

#[derive(Debug, Default)]
struct Arguments {
    command: String,
    positional: Vec<String>,
    flags: HashSet<String>,
    options: HashMap<String, String>,
}

impl Arguments {
    fn parse() -> Result<Self, String> {
        let mut arguments = env::args().skip(1);
        let command = arguments.next().ok_or_else(usage)?;
        let mut parsed = Self {
            command,
            ..Self::default()
        };
        let values: Vec<String> = arguments.collect();
        let mut index = 0;
        while index < values.len() {
            let value = &values[index];
            if let Some(option) = value.strip_prefix("--") {
                if let Some((key, value)) = option.split_once('=') {
                    parsed.options.insert(key.to_owned(), value.to_owned());
                } else if matches!(option, "db" | "json" | "seal" | "help" | "human") {
                    parsed.flags.insert(option.to_owned());
                } else {
                    let next = values.get(index + 1).ok_or_else(|| {
                        format!("option --{option} requires a value\n\n{}", usage())
                    })?;
                    parsed.options.insert(option.to_owned(), next.clone());
                    index += 1;
                }
            } else {
                parsed.positional.push(value.clone());
            }
            index += 1;
        }
        Ok(parsed)
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }

    fn option(&self, name: &str) -> Option<&str> {
        self.options.get(name).map(String::as_str)
    }

    fn required(&self, name: &str) -> Result<&str, String> {
        self.option(name)
            .ok_or_else(|| format!("--{name} is required\n\n{}", usage()))
    }

    fn default_option<'a>(&'a self, name: &str, default: &'a str) -> &'a str {
        self.option(name).unwrap_or(default)
    }
}

fn usage() -> String {
    "usage: quira-content <command> [options]\n\
     \n\
     commands:\n\
       validate <package.json> [--catalog <catalog.json>] [--db --actor <id>] [--seal] [--out <file>] [--json]\n\
       inspect <package.json> | --package-id <id> --version <version> [--db] [--json]\n\
       diff <left.json> <right.json> | --package-id <id> --from <version> --to <version> [--db] [--json]\n\
       approve --package-id <id> --version <version> --hash <sha256> --actor <id> [--role <role>] [--db]\n\
       release --package-id <id> --version <version> --actor <id> --channel <channel> --locale <locale> [--db]\n\
       rollback --package-id <id> --to <version> --actor <id> --channel <channel> --locale <locale> [--db]\n\
       deprecate --package-id <id> --version <version> --actor <id> --reason <text> [--db]\n\
       delivery --channel <channel> --locale <locale> [--schema-version <version>] [--db]\n\
     \n\
     options: --subject <uuid> --topic <uuid> --objective <uuid> --platform <name>\n\
              --schema-version <version> --git-revision <revision> --reason <text>\n\
              --release-id <uuid> --role author|reviewer|publisher|administrator"
        .to_owned()
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}

async fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let arguments = Arguments::parse().map_err(io_error)?;
    if arguments.flag("help") || arguments.command == "help" {
        println!("{}", usage());
        return Ok(ExitCode::SUCCESS);
    }
    match arguments.command.as_str() {
        "validate" => validate(&arguments).await,
        "inspect" => inspect(&arguments).await,
        "diff" => diff(&arguments).await,
        "approve" => approve(&arguments).await,
        "release" => release(&arguments).await,
        "rollback" => rollback(&arguments).await,
        "deprecate" => deprecate(&arguments).await,
        "delivery" => delivery(&arguments).await,
        other => Err(format!("unknown command: {other}\n\n{}", usage()).into()),
    }
}

async fn validate(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let path = arguments
        .positional
        .first()
        .ok_or_else(|| io_error("validate requires a package path"))?;
    let mut package = load_package(path)?;
    if arguments.flag("seal") {
        package.seal()?;
    }
    if let Some(out) = arguments.option("out") {
        std::fs::write(out, serde_json::to_string_pretty(&package)?)?;
    }

    if arguments.flag("db") {
        let actor = actor(arguments, "author")?;
        let repository = postgres_repository().await?;
        let service = ContentService::new(repository);
        let revision = arguments
            .option("git-revision")
            .map(str::to_owned)
            .or_else(git_revision);
        let occurred_at = now_rfc3339();
        let (record, report) = service
            .ingest_and_validate(package, &actor, revision.as_deref(), &occurred_at)
            .await?;
        if arguments.flag("json") {
            print_json(&json!({
                "report": report,
                "record": {
                    "package_id": record.package.package_id,
                    "package_version": record.package.package_version,
                    "status": record.status,
                    "content_hash": record.package.content_hash,
                    "source_revision": record.source_revision,
                }
            }))?;
        } else {
            print_validation(&report, false)?;
        }
        return Ok(if report.valid {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }

    let catalog = if let Some(path) = arguments.option("catalog") {
        load_catalog(path)?
    } else {
        CatalogSnapshot::unavailable()
    };
    let report = validate_package(&package, &catalog);
    print_validation(&report, arguments.flag("json"))?;
    Ok(if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

async fn inspect(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    if let Some(path) = arguments.positional.first() {
        let package = load_package(path)?;
        let value = json!({
            "package_id": package.package_id,
            "package_version": package.package_version,
            "package_kind": package.package_kind,
            "title": package.title,
            "locale": package.locale,
            "content_hash": package.content_hash,
            "sealed": package.content_hash.is_some(),
            "subjects": package.subject_ids.len(),
            "topics": package.topic_ids.len(),
            "objectives": package.objective_ids.len(),
            "lessons": package.lessons.len(),
            "questions": package.questions.len(),
            "assets": package.assets.len(),
            "dependencies": package.dependencies.len(),
        });
        print_json(&value)?;
        return Ok(ExitCode::SUCCESS);
    }
    let package_id = arguments.required("package-id")?;
    let version = arguments.required("version")?;
    let repository = postgres_repository().await?;
    let record = repository
        .get_package(package_id, version)
        .await?
        .ok_or_else(|| format!("package {package_id}@{version} was not found"))?;
    print_json(&record)?;
    Ok(ExitCode::SUCCESS)
}

async fn diff(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    if arguments.positional.len() == 2 {
        let left = load_package(&arguments.positional[0])?;
        let right = load_package(&arguments.positional[1])?;
        let diff = diff_packages(&left, &right)?;
        print_json(&diff)?;
        return Ok(ExitCode::SUCCESS);
    }
    if arguments.positional.len() == 1 {
        return Err(io_error(
            "diff requires two package paths, or --package-id with --from and --to",
        ));
    }
    let package_id = arguments.required("package-id")?;
    let from = arguments.required("from")?;
    let to = arguments.required("to")?;
    let repository = postgres_repository().await?;
    let service = ContentService::new(repository);
    let diff = service.diff(package_id, from, package_id, to).await?;
    print_json(&diff)?;
    Ok(ExitCode::SUCCESS)
}

async fn approve(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let package_id = arguments.required("package-id")?;
    let version = arguments.required("version")?;
    let hash = arguments.required("hash")?;
    let actor = actor(arguments, "reviewer")?;
    let repository = postgres_repository().await?;
    let service = ContentService::new(repository);
    let record = service
        .approve(package_id, version, hash, &actor, &now_rfc3339())
        .await?;
    print_json(&json!({
        "package_id": record.package.package_id,
        "package_version": record.package.package_version,
        "status": record.status,
        "content_hash": record.package.content_hash,
        "approved_by": record.package.approved_by,
    }))?;
    Ok(ExitCode::SUCCESS)
}

async fn release(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let package_id = arguments.required("package-id")?;
    let version = arguments.required("version")?;
    let actor = actor(arguments, "publisher")?;
    let scope = scope(arguments)?;
    let repository = postgres_repository().await?;
    let service = ContentService::new(repository);
    let record = service
        .repository()
        .get_package(package_id, version)
        .await?
        .ok_or_else(|| format!("package {package_id}@{version} was not found"))?;
    let release_id = arguments
        .option("release-id")
        .map(str::to_owned)
        .unwrap_or_else(|| quira_api::domain::ids::EntityId::generate().into_string());
    let occurred_at = now_rfc3339();
    let manifest = service
        .build_manifest(&release_id, &scope, &record.package, &occurred_at)
        .await?;
    let request = ReleaseRequest {
        package_id: package_id.to_owned(),
        package_version: version.to_owned(),
        scope,
        git_revision: arguments
            .option("git-revision")
            .map(str::to_owned)
            .or_else(git_revision),
        reason: arguments
            .default_option("reason", "release approved content package")
            .to_owned(),
        actor,
        occurred_at,
    };
    let release = service.release(&request, &manifest).await?;
    print_json(&release)?;
    Ok(ExitCode::SUCCESS)
}

async fn rollback(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let package_id = arguments.required("package-id")?;
    let version = arguments.required("to")?;
    let actor = actor(arguments, "publisher")?;
    let scope = scope(arguments)?;
    let repository = postgres_repository().await?;
    let service = ContentService::new(repository);
    let record = service
        .repository()
        .get_package(package_id, version)
        .await?
        .ok_or_else(|| format!("package {package_id}@{version} was not found"))?;
    let release_id = arguments
        .option("release-id")
        .map(str::to_owned)
        .unwrap_or_else(|| quira_api::domain::ids::EntityId::generate().into_string());
    let occurred_at = now_rfc3339();
    let manifest = service
        .build_manifest(&release_id, &scope, &record.package, &occurred_at)
        .await?;
    let request = RollbackRequest {
        package_id: package_id.to_owned(),
        package_version: version.to_owned(),
        scope,
        git_revision: arguments
            .option("git-revision")
            .map(str::to_owned)
            .or_else(git_revision),
        reason: arguments
            .default_option("reason", "rollback to a previously published version")
            .to_owned(),
        actor,
        occurred_at,
    };
    let release = service.rollback(&request, &manifest).await?;
    print_json(&release)?;
    Ok(ExitCode::SUCCESS)
}

async fn deprecate(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let package_id = arguments.required("package-id")?;
    let version = arguments.required("version")?;
    let reason = arguments.required("reason")?;
    let actor = actor(arguments, "publisher")?;
    let repository = postgres_repository().await?;
    let service = ContentService::new(repository);
    let record = service
        .deprecate(package_id, version, &actor, reason, &now_rfc3339())
        .await?;
    print_json(&json!({
        "package_id": record.package.package_id,
        "package_version": record.package.package_version,
        "status": record.status,
        "deprecation_reason": reason,
    }))?;
    Ok(ExitCode::SUCCESS)
}

async fn delivery(arguments: &Arguments) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let scope = scope(arguments)?;
    let repository = postgres_repository().await?;
    let manifest = repository.resolve_delivery(&scope).await?;
    print_json(&manifest)?;
    Ok(ExitCode::SUCCESS)
}

fn scope(arguments: &Arguments) -> Result<DeliveryScope, Box<dyn std::error::Error>> {
    let scope = DeliveryScope {
        channel: arguments.required("channel")?.to_owned(),
        subject_id: optional_entity_id(arguments.option("subject"))?,
        topic_id: optional_entity_id(arguments.option("topic"))?,
        objective_id: optional_entity_id(arguments.option("objective"))?,
        locale: arguments.required("locale")?.to_owned(),
        schema_version: arguments
            .default_option("schema-version", CONTENT_DELIVERY_SCHEMA_VERSION)
            .to_owned(),
        platform: arguments.option("platform").map(str::to_owned),
    };
    scope.validate()?;
    Ok(scope)
}

fn optional_entity_id(
    value: Option<&str>,
) -> Result<Option<quira_api::domain::ids::EntityId>, Box<dyn std::error::Error>> {
    value
        .map(|value| quira_api::domain::ids::EntityId::parse(value).map_err(io_error))
        .transpose()
}

fn actor(
    arguments: &Arguments,
    default_role: &str,
) -> Result<ContentActor, Box<dyn std::error::Error>> {
    let actor_id = arguments.required("actor")?;
    let role = actor_role_from_str(arguments.default_option("role", default_role))?;
    Ok(ContentActor::human(actor_id, role)?)
}

fn load_package(path: &str) -> Result<ContentPackage, Box<dyn std::error::Error>> {
    let contents = std::fs::read_to_string(path)
        .map_err(|error| io_error(format!("could not read {path}: {error}")))?;
    Ok(ContentPackage::parse(&contents)?)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogFile {
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    subjects: Vec<String>,
    #[serde(default)]
    topics: Vec<CatalogTopic>,
    #[serde(default)]
    objectives: Vec<CatalogObjective>,
    #[serde(default)]
    questions: Vec<CatalogQuestion>,
    #[serde(default)]
    assets: Vec<CatalogAsset>,
    #[serde(default)]
    packages: Vec<ContentPackage>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogTopic {
    id: String,
    subject_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogObjective {
    id: String,
    topic_id: String,
    subject_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogQuestion {
    id: String,
    objective_id: String,
    content_hash: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogAsset {
    id: String,
    content_hash: String,
}

fn load_catalog(path: &str) -> Result<CatalogSnapshot, Box<dyn std::error::Error>> {
    let contents = std::fs::read_to_string(path)
        .map_err(|error| io_error(format!("could not read {path}: {error}")))?;
    let file: CatalogFile = serde_json::from_str(&contents)?;
    let mut catalog = CatalogSnapshot::empty();
    for source in file.sources {
        catalog.insert_source(source);
    }
    for subject in file.subjects {
        catalog.insert_subject(subject);
    }
    for topic in file.topics {
        catalog.insert_topic(topic.id, topic.subject_id);
    }
    for objective in file.objectives {
        catalog.insert_objective(objective.id, objective.topic_id, objective.subject_id);
    }
    for question in file.questions {
        catalog.insert_question_version(question.id, question.objective_id, question.content_hash);
    }
    for asset in file.assets {
        catalog.insert_asset(asset.id, asset.content_hash);
    }
    for package in file.packages {
        catalog.insert_package(package);
    }
    Ok(catalog)
}

async fn postgres_repository() -> Result<PostgresContentRepository, Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let database_url = config
        .database_url
        .as_deref()
        .ok_or_else(|| io_error("DATABASE_URL is required for --db operations"))?;
    let pool = db::connect(database_url, config.database_max_connections).await?;
    Ok(PostgresContentRepository::new(pool))
}

fn git_revision() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let revision = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    if revision.is_empty() {
        None
    } else {
        Some(revision)
    }
}

fn print_validation(
    report: &ValidationReport,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if json_output {
        print_json(report)?;
        return Ok(());
    }
    println!(
        "{} {}@{} ({})",
        if report.valid { "VALID" } else { "INVALID" },
        report.package_id,
        report.package_version,
        report.content_hash
    );
    println!(
        "{} error(s), {} warning(s)",
        report.error_count(),
        report.warning_count()
    );
    for issue in &report.issues {
        println!(
            "  [{:?}] {} {}: {}",
            issue.severity, issue.code, issue.path, issue.message
        );
    }
    Ok(())
}

fn print_json<T: Serialize>(value: &T) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn io_error(message: impl ToString) -> Box<dyn std::error::Error> {
    Box::new(std::io::Error::other(message.to_string()))
}
