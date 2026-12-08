use crate::{
    models::{DatabaseKind, DbInstance, QueryResult},
    process,
};
use anyhow::{bail, Context, Result};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const MAX_ROWS: usize = 500;
const MAX_BYTES: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

/// 在受管实例上执行一条 SQL / Redis 命令。命令通过官方 CLI 执行，
/// 密码只通过环境变量传递，不进入进程参数。
pub async fn execute(
    instance: &DbInstance,
    runtime: &Path,
    password: &str,
    input: &str,
) -> Result<QueryResult> {
    let statement = input.trim();
    if statement.is_empty() {
        bail!("请输入要执行的语句");
    }
    if instance.kind != DatabaseKind::Redis && !is_single_statement(statement) {
        bail!("一次只能执行一条语句");
    }
    let started = Instant::now();
    match instance.kind {
        DatabaseKind::Mariadb => {
            let args = vec![
                "--protocol=TCP".into(),
                "--default-character-set=utf8mb4".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                "--user=root".into(),
                "--batch".into(),
            ];
            let output = process::run_capture(
                &process::binary(runtime, "mariadb"),
                instance,
                &args,
                Some(statement),
                Some(("MYSQL_PWD", password)),
                TIMEOUT,
            )
            .await?;
            let (columns, rows) = parse_tsv(&output);
            Ok(finish_table(columns, rows, started))
        }
        DatabaseKind::Milvus | DatabaseKind::Meilisearch | DatabaseKind::Influxdb => {
            bail!("该数据库暂不支持内置查询台，请使用官方客户端或 REST API 工具")
        }
        DatabaseKind::Mysql => {
            let args = vec![
                "--protocol=TCP".into(),
                "--default-character-set=utf8mb4".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                format!("--user={}", instance.username),
                "--batch".into(),
            ];
            let output = process::run_capture(
                &process::binary(runtime, "mysql"),
                instance,
                &args,
                Some(statement),
                Some(("MYSQL_PWD", password)),
                TIMEOUT,
            )
            .await?;
            let (columns, rows) = parse_tsv(&output);
            Ok(finish_table(columns, rows, started))
        }
        DatabaseKind::Postgres => {
            let args = vec![
                "--csv".into(),
                "-q".into(),
                "-v".into(),
                "ON_ERROR_STOP=1".into(),
                "--host=127.0.0.1".into(),
                "--port".into(),
                instance.port.to_string(),
                "--username".into(),
                instance.username.clone(),
                "--dbname".into(),
                "postgres".into(),
            ];
            let output = process::run_capture(
                &process::binary(runtime, "psql"),
                instance,
                &args,
                Some(statement),
                Some(("PGPASSWORD", password)),
                TIMEOUT,
            )
            .await?;
            let (columns, rows) = parse_csv(&output)?;
            Ok(finish_table(columns, rows, started))
        }
        DatabaseKind::Redis => {
            let args = vec![
                "--no-auth-warning".into(),
                "--host".into(),
                "127.0.0.1".into(),
                "--port".into(),
                instance.port.to_string(),
            ];
            let output = process::run_capture(
                &process::redis_binary(runtime, "redis-cli"),
                instance,
                &args,
                Some(statement),
                Some(("REDISCLI_AUTH", password)),
                TIMEOUT,
            )
            .await?;
            let text = output.trim_end();
            Ok(QueryResult {
                columns: vec!["result".into()],
                rows: vec![vec![truncate_text(text, MAX_BYTES)]],
                affected: None,
                elapsed_ms: started.elapsed().as_millis() as u64,
                truncated: text.len() > MAX_BYTES,
                message: Some(if text.is_empty() {
                    "命令已执行".into()
                } else {
                    "命令执行成功".into()
                }),
                kind: "message".into(),
            })
        }
        DatabaseKind::Mongodb => {
            bail!("MongoDB 暂不支持命令控制台，请复制连接串在 mongosh 或 Compass 中操作")
        }
    }
}

fn finish_table(columns: Vec<String>, rows: Vec<Vec<String>>, started: Instant) -> QueryResult {
    let elapsed_ms = started.elapsed().as_millis() as u64;
    if columns.is_empty() && rows.is_empty() {
        return QueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            affected: None,
            elapsed_ms,
            truncated: false,
            message: Some("语句执行成功".into()),
            kind: "message".into(),
        };
    }
    let (rows, truncated) = limit_rows(rows);
    QueryResult {
        columns,
        rows,
        affected: None,
        elapsed_ms,
        truncated,
        message: None,
        kind: "table".into(),
    }
}

fn limit_rows(mut rows: Vec<Vec<String>>) -> (Vec<Vec<String>>, bool) {
    let mut truncated = false;
    if rows.len() > MAX_ROWS {
        rows.truncate(MAX_ROWS);
        truncated = true;
    }
    let mut bytes = 0;
    let mut keep = 0;
    for row in &rows {
        bytes += row.iter().map(|cell| cell.len() + 1).sum::<usize>();
        if bytes > MAX_BYTES {
            truncated = true;
            break;
        }
        keep += 1;
    }
    if keep == 0 && !rows.is_empty() {
        keep = 1;
    }
    rows.truncate(keep);
    (rows, truncated)
}

/// MySQL `--batch` 输出为 TSV：首行列名，`\t` `\n` `\\` 等被转义。
fn parse_tsv(output: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut lines = output.lines().filter(|line| !line.is_empty());
    let Some(header) = lines.next() else {
        return (Vec::new(), Vec::new());
    };
    let columns = header.split('\t').map(unescape_mysql).collect();
    let rows = lines
        .map(|line| line.split('\t').map(unescape_mysql).collect())
        .collect();
    (columns, rows)
}

fn unescape_mysql(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// psql `--csv` 输出为带表头的标准 CSV。
fn parse_csv(output: &str) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    if output.trim().is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(output.as_bytes());
    let columns = reader
        .headers()
        .context("无法解析查询结果")?
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<_>>();
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.context("无法解析查询结果")?;
        rows.push(record.iter().map(|value| value.to_string()).collect());
    }
    Ok((columns, rows))
}

/// 允许末尾分号，但拒绝一次提交多条语句。
fn is_single_statement(sql: &str) -> bool {
    let mut chars = sql.chars().peekable();
    let mut quote: Option<char> = None;
    let mut semicolons = 0;
    while let Some(c) = chars.next() {
        if let Some(mark) = quote {
            if c == mark {
                if mark == '\'' && chars.peek() == Some(&'\'') {
                    chars.next();
                } else {
                    quote = None;
                }
            } else if c == '\\' {
                chars.next();
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            ';' => semicolons += 1,
            _ => {}
        }
    }
    let trimmed = sql.trim_end();
    semicolons <= 1 && (semicolons == 0 || trimmed.ends_with(';'))
}

fn truncate_text(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut start = text.len() - limit;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mysql_tsv_with_escapes() {
        let output = "id\tname\tnote\n1\talpha\tline1\\nline2\n2\tbeta\t\n";
        let (columns, rows) = parse_tsv(output);
        assert_eq!(columns, vec!["id", "name", "note"]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][2], "line1\nline2");
        assert_eq!(rows[1][2], "");
    }

    #[test]
    fn parses_empty_result() {
        let (columns, rows) = parse_tsv("");
        assert!(columns.is_empty());
        assert!(rows.is_empty());
    }

    #[test]
    fn parses_psql_csv() {
        let output = "id,name\n1,\"alpha, beta\"\n2,gamma\n";
        let (columns, rows) = parse_csv(output).unwrap();
        assert_eq!(columns, vec!["id", "name"]);
        assert_eq!(rows[0][1], "alpha, beta");
        assert_eq!(rows[1][1], "gamma");
    }

    #[test]
    fn accepts_single_statement() {
        assert!(is_single_statement("SELECT 1"));
        assert!(is_single_statement("SELECT 1;"));
        assert!(is_single_statement("SELECT ';' AS semi;"));
        assert!(!is_single_statement("SELECT 1; SELECT 2"));
        assert!(!is_single_statement("SELECT 1; SELECT 2;"));
    }

    #[test]
    fn limits_rows() {
        let rows = vec![vec!["x".to_string()]; MAX_ROWS + 5];
        let (limited, truncated) = limit_rows(rows);
        assert_eq!(limited.len(), MAX_ROWS);
        assert!(truncated);
    }
}
