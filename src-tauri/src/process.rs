use crate::models::{DatabaseKind, DbInstance};
use anyhow::{bail, Context, Result};
use std::{
    fs::File,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};

pub struct ManagedProcess {
    pub child: Child,
    #[cfg(windows)]
    _job: Job,
}

#[cfg(windows)]
struct Job(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
unsafe impl Send for Job {}
#[cfg(windows)]
unsafe impl Sync for Job {}
#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

pub fn binary(runtime: &Path, name: &str) -> PathBuf {
    runtime.join("bin").join(format!("{name}.exe"))
}

pub(crate) fn redis_binary(runtime: &Path, name: &str) -> PathBuf {
    runtime.join(format!("{name}.exe"))
}

/// Milvus Lite 是纯 Python 引擎，随运行时内置便携 Python。
fn python_binary(runtime: &Path) -> PathBuf {
    runtime.join("python").join("python.exe")
}

fn base_command(executable: &Path, instance: &DbInstance) -> Command {
    let mut command = Command::new(executable);
    command.current_dir(instance.root.join("tmp"));
    command
        .env("TEMP", instance.root.join("tmp"))
        .env("TMP", instance.root.join("tmp"));
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        command.creation_flags(0x08000000);
    }
    command
}

pub async fn run_checked(
    executable: &Path,
    instance: &DbInstance,
    args: &[String],
    input: Option<&str>,
    secret_env: Option<(&str, &str)>,
) -> Result<String> {
    run_capture(
        executable,
        instance,
        args,
        input,
        secret_env,
        Duration::from_secs(90),
    )
    .await
}

pub async fn run_capture(
    executable: &Path,
    instance: &DbInstance,
    args: &[String],
    input: Option<&str>,
    secret_env: Option<(&str, &str)>,
    timeout: Duration,
) -> Result<String> {
    let mut command = base_command(executable, instance);
    command.env("PGCONNECT_TIMEOUT", "2");
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    if let Some((key, value)) = secret_env {
        command.env(key, value);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("无法启动 {}", executable.display()))?;
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .await?;
    }
    let output = tokio::time::timeout(timeout, child.wait_with_output())
        .await
        .context("数据库命令执行超时")??;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        bail!("数据库命令失败：{}", redact(&format!("{stdout}\n{stderr}")));
    }
    Ok(stdout)
}

pub async fn initialize(instance: &DbInstance, runtime: &Path, password: &str) -> Result<()> {
    let data = instance.root.join("data");
    if data
        .read_dir()
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
    {
        return Ok(());
    }
    match instance.kind {
        DatabaseKind::Mysql => {
            let compatible_root = crate::native_path::mysql_compatible_root(
                instance
                    .root
                    .parent()
                    .and_then(Path::parent)
                    .context("实例目录结构无效")?,
            )?;
            let compatible_runtime = compatible_root.join("runtimes").join(&instance.runtime_id);
            let args = vec![
                "--initialize-insecure".into(),
                format!("--basedir={}", compatible_runtime.display()),
                format!(
                    "--datadir={}",
                    compatible_root
                        .join("instances")
                        .join(&instance.id)
                        .join("data")
                        .display()
                ),
                "--console".into(),
            ];
            run_checked(
                &binary(&compatible_runtime, "mysqld"),
                instance,
                &args,
                None,
                None,
            )
            .await?;
        }
        DatabaseKind::Postgres => {
            let password_file = instance.root.join("config").join(".init-password");
            std::fs::write(&password_file, password)?;
            let args = vec![
                "-D".into(),
                data.display().to_string(),
                "-U".into(),
                instance.username.clone(),
                "-A".into(),
                "scram-sha-256".into(),
                "--pwfile".into(),
                password_file.display().to_string(),
                "--encoding=UTF8".into(),
                "--locale=C".into(),
            ];
            let result = run_checked(&binary(runtime, "initdb"), instance, &args, None, None).await;
            let _ = std::fs::remove_file(password_file);
            result?;
        }
        DatabaseKind::Mongodb => {
            std::fs::create_dir_all(&data)?;
        }
        DatabaseKind::Redis => std::fs::create_dir_all(&data)?,
        DatabaseKind::Mariadb => {
            let compatible_root = crate::native_path::mysql_compatible_root(
                instance
                    .root
                    .parent()
                    .and_then(Path::parent)
                    .context("实例目录结构无效")?,
            )?;
            // 与 MySQL 一样：数据目录经 ASCII 目录联接访问，初始化阶段不设置密码，
            // 首次启动后再通过客户端设置，避免密码出现在进程参数中。
            let args = vec![format!(
                "--datadir={}",
                compatible_root
                    .join("instances")
                    .join(&instance.id)
                    .join("data")
                    .display()
            )];
            run_checked(
                &binary(runtime, "mariadb-install-db"),
                instance,
                &args,
                None,
                None,
            )
            .await?;
        }
        DatabaseKind::Milvus | DatabaseKind::Meilisearch | DatabaseKind::Influxdb => {
            std::fs::create_dir_all(&data)?;
        }
    }
    Ok(())
}

pub fn write_config(instance: &DbInstance, _runtime: &Path, bootstrap: bool) -> Result<()> {
    let config = instance.root.join("config");
    let data = normalized(&instance.root.join("data"));
    let logs = normalized(&instance.root.join("logs").join("server.log"));
    match instance.kind {
        DatabaseKind::Mysql => {
            let root = crate::native_path::mysql_compatible_root(instance.root.parent().and_then(Path::parent).context("实例目录结构无效")?)?;
            let instance_dir = root.join("instances").join(&instance.id);
            std::fs::write(config.join("my.ini"), format!("[mysqld]\nbasedir=\"{}\"\ndatadir=\"{}\"\nport={}\nbind-address=127.0.0.1\nmysqlx=OFF\ntmpdir=\"{}\"\nlog_error=\"{}\"\nskip-log-bin\n", normalized(&root.join("runtimes").join(&instance.runtime_id)), normalized(&instance_dir.join("data")), instance.port, normalized(&instance_dir.join("tmp")), normalized(&instance_dir.join("logs").join("server.log"))))?;
        }
        DatabaseKind::Postgres => {
            let settings = format!("\n# Obsidian managed\nlisten_addresses = '127.0.0.1'\nport = {}\npassword_encryption = 'scram-sha-256'\nlogging_collector = off\n", instance.port);
            let path = instance.root.join("data").join("postgresql.conf");
            let current = std::fs::read_to_string(&path).unwrap_or_default();
            let base = current.split("\n# Obsidian managed").next().unwrap_or("");
            std::fs::write(path, format!("{base}{settings}"))?;
            std::fs::write(instance.root.join("data").join("pg_hba.conf"), "host all all 127.0.0.1/32 scram-sha-256\nhost all all ::1/128 scram-sha-256\n")?;
        }
        DatabaseKind::Mariadb => {
            let root = crate::native_path::mysql_compatible_root(instance.root.parent().and_then(Path::parent).context("实例目录结构无效")?)?;
            let instance_dir = root.join("instances").join(&instance.id);
            std::fs::write(config.join("my.ini"), format!("[mysqld]\nbasedir=\"{}\"\ndatadir=\"{}\"\nport={}\nbind-address=127.0.0.1\ntmpdir=\"{}\"\nlog_error=\"{}\"\nskip-log-bin\n", normalized(&root.join("runtimes").join(&instance.runtime_id)), normalized(&instance_dir.join("data")), instance.port, normalized(&instance_dir.join("tmp")), normalized(&instance_dir.join("logs").join("server.log"))))?;
        }
        // 这三个数据库通过启动参数配置，不写入配置文件。
        DatabaseKind::Milvus | DatabaseKind::Meilisearch | DatabaseKind::Influxdb => {}
        DatabaseKind::Mongodb => std::fs::write(config.join("mongod.cfg"), format!("storage:\n  dbPath: \"{}\"\nsystemLog:\n  destination: file\n  path: \"{}\"\n  logAppend: true\nnet:\n  bindIp: 127.0.0.1\n  port: {}\nsecurity:\n  authorization: {}\n", data, logs, instance.port, if bootstrap { "disabled" } else { "enabled" }))?,
        DatabaseKind::Redis => write_redis_config(instance, &crate::credentials::load(&instance.id)?)?,
    }
    Ok(())
}

pub fn write_redis_config(instance: &DbInstance, password: &str) -> Result<()> {
    let config = format!(
        "bind 127.0.0.1\nprotected-mode yes\nport {}\ndir \"{}\"\ndbfilename \"dump.rdb\"\nlogfile \"\"\nsave 3600 1 300 100 60 10000\nappendonly no\nrequirepass \"{}\"\n",
        instance.port,
        normalized(&instance.root.join("data")),
        redis_literal(password),
    );
    std::fs::write(instance.root.join("config").join("redis.conf"), config)?;
    Ok(())
}

/// 启动器重启后只认同 PID 与预期数据库可执行文件同时匹配的进程。
/// 这样即使 PID 被系统复用，也不会误操作其他程序。
pub fn pid_matches(instance: &DbInstance, runtime: &Path, pid: u32) -> bool {
    let executable_name = match instance.kind {
        DatabaseKind::Mysql => "mysqld",
        DatabaseKind::Postgres => "postgres",
        DatabaseKind::Mongodb => "mongod",
        DatabaseKind::Redis => "redis-server",
        DatabaseKind::Milvus => "",
        DatabaseKind::Meilisearch => "meilisearch",
        DatabaseKind::Influxdb => "influxdb3",
        DatabaseKind::Mariadb => "mariadbd",
    };
    let expected = if instance.kind == DatabaseKind::Milvus {
        python_binary(runtime)
    } else if matches!(instance.kind, DatabaseKind::Mysql | DatabaseKind::Mariadb) {
        let Ok(root) = crate::native_path::mysql_compatible_root(
            instance
                .root
                .parent()
                .and_then(Path::parent)
                .unwrap_or(runtime),
        ) else {
            return false;
        };
        binary(
            &root.join("runtimes").join(&instance.runtime_id),
            executable_name,
        )
    } else if matches!(
        instance.kind,
        DatabaseKind::Redis | DatabaseKind::Meilisearch | DatabaseKind::Influxdb
    ) {
        redis_binary(runtime, executable_name)
    } else {
        binary(runtime, executable_name)
    };
    let system = sysinfo::System::new_all();
    let Some(process) = system.process(sysinfo::Pid::from_u32(pid)) else {
        return false;
    };
    let Some(actual) = process.exe() else {
        return false;
    };
    match (
        std::fs::canonicalize(actual),
        std::fs::canonicalize(expected),
    ) {
        (Ok(actual), Ok(expected)) => actual == expected,
        _ => false,
    }
}
pub async fn spawn(
    instance: &DbInstance,
    runtime: &Path,
    bootstrap: bool,
) -> Result<ManagedProcess> {
    write_config(instance, runtime, bootstrap)?;
    let mysql_root = if matches!(instance.kind, DatabaseKind::Mysql | DatabaseKind::Mariadb) {
        Some(crate::native_path::mysql_compatible_root(
            instance
                .root
                .parent()
                .and_then(Path::parent)
                .context("实例目录结构无效")?,
        )?)
    } else {
        None
    };
    let data_dir = instance.root.join("data").display().to_string();
    let bind = format!("127.0.0.1:{}", instance.port);
    let (executable, args) = match instance.kind {
        DatabaseKind::Mysql => (
            binary(
                &mysql_root
                    .as_ref()
                    .unwrap()
                    .join("runtimes")
                    .join(&instance.runtime_id),
                "mysqld",
            ),
            vec!["--defaults-file=my.ini".into(), "--console".into()],
        ),
        DatabaseKind::Mariadb => (
            binary(
                &mysql_root
                    .as_ref()
                    .unwrap()
                    .join("runtimes")
                    .join(&instance.runtime_id),
                "mariadbd",
            ),
            vec!["--defaults-file=my.ini".into(), "--console".into()],
        ),
        DatabaseKind::Postgres => (
            binary(runtime, "postgres"),
            vec![
                "-D".into(),
                instance.root.join("data").display().to_string(),
            ],
        ),
        DatabaseKind::Mongodb => (
            binary(runtime, "mongod"),
            vec!["--config=mongod.cfg".into()],
        ),
        // MSYS2 版 Redis 无法直接解析 Windows 绝对配置路径，使用配置目录内的相对路径。
        DatabaseKind::Redis => (
            redis_binary(runtime, "redis-server"),
            vec!["redis.conf".into()],
        ),
        DatabaseKind::Milvus => (
            python_binary(runtime),
            vec![
                "-m".into(),
                "milvus_lite".into(),
                "server".into(),
                "--data-dir".into(),
                data_dir.clone(),
                "--host".into(),
                "127.0.0.1".into(),
                "--port".into(),
                instance.port.to_string(),
            ],
        ),
        DatabaseKind::Meilisearch => (
            redis_binary(runtime, "meilisearch"),
            vec![
                "--db-path".into(),
                data_dir.clone(),
                "--http-addr".into(),
                bind.clone(),
            ],
        ),
        DatabaseKind::Influxdb => (
            redis_binary(runtime, "influxdb3"),
            vec![
                "serve".into(),
                "--node-id".into(),
                instance.id.clone(),
                "--object-store".into(),
                "file".into(),
                "--data-dir".into(),
                data_dir.clone(),
                "--http-bind".into(),
                bind.clone(),
                // 本地开发模式：仅监听 127.0.0.1，关闭令牌鉴权，免去首次创建令牌的步骤。
                "--without-auth".into(),
            ],
        ),
    };
    if !executable.is_file() {
        bail!("找不到数据库程序：{}", executable.display());
    }
    let mut command = base_command(&executable, instance);
    if matches!(
        instance.kind,
        DatabaseKind::Mysql
            | DatabaseKind::Mariadb
            | DatabaseKind::Mongodb
            | DatabaseKind::Redis
    ) {
        // 避免 Windows 数据库程序无法解析非 ASCII 的配置文件绝对路径。
        if matches!(instance.kind, DatabaseKind::Mysql | DatabaseKind::Mariadb) {
            command.current_dir(
                mysql_root
                    .as_ref()
                    .unwrap()
                    .join("instances")
                    .join(&instance.id)
                    .join("config"),
            );
        } else {
            command.current_dir(instance.root.join("config"));
        }
    }
    if instance.kind == DatabaseKind::Meilisearch {
        // 主密钥只通过环境变量传递，不进入进程参数。
        if let Ok(key) = crate::credentials::load(&instance.id) {
            if !key.is_empty() {
                command.env("MEILI_MASTER_KEY", key);
            }
        }
    }
    let _ = bind;
    for name in ["launcher.log", "server.log"] {
        rotate_log(&instance.root.join("logs").join(name))?;
    }
    let log = File::options()
        .create(true)
        .append(true)
        .open(instance.root.join("logs").join("launcher.log"))?;
    command
        .args(args)
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .kill_on_drop(true);
    let child = command.spawn().context("无法启动数据库进程")?;
    #[cfg(windows)]
    let _job = assign_job(child.id().context("数据库进程没有 PID")?)?;
    Ok(ManagedProcess {
        child,
        #[cfg(windows)]
        _job,
    })
}

fn rotate_log(path: &Path) -> Result<()> {
    const MAX_LOG_BYTES: u64 = 8 * 1024 * 1024;
    if path
        .metadata()
        .map(|meta| meta.len() > MAX_LOG_BYTES)
        .unwrap_or(false)
    {
        let previous = path.with_extension("previous.log");
        if previous.exists() {
            std::fs::remove_file(&previous)?;
        }
        std::fs::rename(path, previous)?;
    }
    Ok(())
}
#[cfg(windows)]
fn assign_job(pid: u32) -> Result<Job> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
                SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            },
            Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE},
        },
    };
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            bail!("无法创建进程 Job Object");
        }
        let job = Job(handle);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const _,
            std::mem::size_of_val(&info) as u32,
        ) == 0
        {
            bail!("无法配置进程树限制");
        }
        let process = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
        if process.is_null() {
            bail!("无法打开数据库进程");
        }
        let result = AssignProcessToJobObject(handle, process);
        CloseHandle(process);
        if result == 0 {
            bail!("无法将数据库加入 Job Object");
        }
        Ok(job)
    }
}

pub async fn wait_until_ready(
    instance: &DbInstance,
    runtime: &Path,
    password: Option<&str>,
) -> Result<()> {
    let mut last = None;
    for _ in 0..45 {
        match health(instance, runtime, password).await {
            Ok(()) => return Ok(()),
            Err(error) => last = Some(error),
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
    bail!(
        "数据库健康检查超时：{}",
        last.map(|e| redact(&e.to_string())).unwrap_or_default()
    )
}

pub async fn health(instance: &DbInstance, runtime: &Path, password: Option<&str>) -> Result<()> {
    match instance.kind {
        DatabaseKind::Mysql => {
            let args = vec![
                "--protocol=TCP".into(),
                "--connect-timeout=2".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                "--user=root".into(),
                "--batch".into(),
                "--skip-column-names".into(),
                "-e".into(),
                "SELECT 1".into(),
            ];
            run_checked(
                &binary(runtime, "mysql"),
                instance,
                &args,
                None,
                Some(("MYSQL_PWD", password.unwrap_or(""))),
            )
            .await?;
        }
        DatabaseKind::Postgres => {
            let args = vec![
                "-h".into(),
                "127.0.0.1".into(),
                "-p".into(),
                instance.port.to_string(),
                "-U".into(),
                instance.username.clone(),
                "-d".into(),
                "postgres".into(),
                "-tAc".into(),
                "SELECT 1".into(),
            ];
            run_checked(
                &binary(runtime, "psql"),
                instance,
                &args,
                None,
                Some(("PGPASSWORD", password.unwrap_or(""))),
            )
            .await?;
        }
        DatabaseKind::Mongodb => {
            let uri = match password { Some(password) => format!("mongodb://{}:{}@127.0.0.1:{}/admin?directConnection=true&serverSelectionTimeoutMS=1000", urlencoding(&instance.username), urlencoding(password), instance.port), None => format!("mongodb://127.0.0.1:{}/admin?directConnection=true&serverSelectionTimeoutMS=1000", instance.port) };
            mongodb::Client::with_uri_str(uri)
                .await?
                .database("admin")
                .run_command(mongodb::bson::doc! { "ping": 1 })
                .await?;
        }
        DatabaseKind::Redis => {
            let output = run_checked(
                &redis_binary(runtime, "redis-cli"),
                instance,
                &[
                    "-h".into(),
                    "127.0.0.1".into(),
                    "-p".into(),
                    instance.port.to_string(),
                    "--no-auth-warning".into(),
                    "PING".into(),
                ],
                None,
                Some(("REDISCLI_AUTH", password.unwrap_or(""))),
            )
            .await?;
            if !output.contains("PONG") {
                bail!("Redis 未通过 PING 健康检查");
            }
        }
        DatabaseKind::Mariadb => {
            let args = vec![
                "--protocol=TCP".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                "--user=root".into(),
                "--batch".into(),
                "--skip-column-names".into(),
                "-e".into(),
                "SELECT 1".into(),
            ];
            run_checked(
                &binary(runtime, "mariadb"),
                instance,
                &args,
                None,
                Some(("MYSQL_PWD", password.unwrap_or(""))),
            )
            .await?;
        }
        DatabaseKind::Milvus => {
            // Milvus Lite 暴露 gRPC 端口，用 TCP 连通性确认服务已就绪。
            tokio::time::timeout(
                Duration::from_secs(2),
                tokio::net::TcpStream::connect(("127.0.0.1", instance.port)),
            )
            .await
            .context("Milvus Lite 端口未就绪")??;
        }
        DatabaseKind::Meilisearch | DatabaseKind::Influxdb => {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(2))
                .build()?;
            let response = client
                .get(format!("http://127.0.0.1:{}/health", instance.port))
                .send()
                .await
                .context("HTTP 健康检查请求失败")?;
            if !response.status().is_success() {
                bail!("HTTP 健康检查返回 {}", response.status());
            }
        }
    }
    Ok(())
}

pub async fn initialize_mysql_password(
    instance: &DbInstance,
    runtime: &Path,
    password: &str,
) -> Result<()> {
    let sql = format!(
        "ALTER USER 'root'@'localhost' IDENTIFIED BY '{}';\n",
        sql_literal(password)
    );
    let args = vec![
        "--protocol=TCP".into(),
        "--host=127.0.0.1".into(),
        format!("--port={}", instance.port),
        "--user=root".into(),
        "--connect-expired-password".into(),
    ];
    run_checked(
        &binary(runtime, "mysql"),
        instance,
        &args,
        Some(&sql),
        Some(("MYSQL_PWD", "")),
    )
    .await?;
    Ok(())
}

pub async fn initialize_mariadb_password(
    instance: &DbInstance,
    runtime: &Path,
    password: &str,
) -> Result<()> {
    // 初始化阶段 root 为空密码，首次启动后通过 stdin 传入 SQL 设置密码。
    let sql = format!(
        "ALTER USER 'root'@'localhost' IDENTIFIED BY '{}';\n",
        sql_literal(password)
    );
    let args = vec![
        "--protocol=TCP".into(),
        "--host=127.0.0.1".into(),
        format!("--port={}", instance.port),
        "--user=root".into(),
    ];
    run_checked(
        &binary(runtime, "mariadb"),
        instance,
        &args,
        Some(&sql),
        Some(("MYSQL_PWD", "")),
    )
    .await?;
    Ok(())
}

pub async fn change_password(
    instance: &DbInstance,
    runtime: &Path,
    old_password: &str,
    new_password: &str,
) -> Result<()> {
    match instance.kind {
        DatabaseKind::Mysql => {
            let sql = format!(
                "ALTER USER 'root'@'localhost' IDENTIFIED BY '{}';\n",
                sql_literal(new_password)
            );
            let args = vec![
                "--protocol=TCP".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                "--user=root".into(),
                "--connect-expired-password".into(),
            ];
            run_checked(
                &binary(runtime, "mysql"),
                instance,
                &args,
                Some(&sql),
                Some(("MYSQL_PWD", old_password)),
            )
            .await?;
        }
        DatabaseKind::Mariadb => {
            let sql = format!(
                "ALTER USER 'root'@'localhost' IDENTIFIED BY '{}';\n",
                sql_literal(new_password)
            );
            let args = vec![
                "--protocol=TCP".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                "--user=root".into(),
            ];
            run_checked(
                &binary(runtime, "mariadb"),
                instance,
                &args,
                Some(&sql),
                Some(("MYSQL_PWD", old_password)),
            )
            .await?;
        }
        DatabaseKind::Milvus | DatabaseKind::Meilisearch | DatabaseKind::Influxdb => {
            bail!("该数据库不支持在线修改访问密钥")
        }
        DatabaseKind::Postgres => {
            let sql = format!(
                "ALTER ROLE \"{}\" WITH PASSWORD '{}';\n",
                instance.username.replace('"', "\"\""),
                sql_literal(new_password)
            );
            let args = vec![
                "-h".into(),
                "127.0.0.1".into(),
                "-p".into(),
                instance.port.to_string(),
                "-U".into(),
                instance.username.clone(),
                "-d".into(),
                "postgres".into(),
                "-v".into(),
                "ON_ERROR_STOP=1".into(),
            ];
            run_checked(
                &binary(runtime, "psql"),
                instance,
                &args,
                Some(&sql),
                Some(("PGPASSWORD", old_password)),
            )
            .await?;
        }
        DatabaseKind::Mongodb => {
            let uri = format!(
                "mongodb://{}:{}@127.0.0.1:{}/admin?directConnection=true",
                urlencoding(&instance.username),
                urlencoding(old_password),
                instance.port
            );
            mongodb::Client::with_uri_str(uri)
                .await?
                .database("admin")
                .run_command(
                    mongodb::bson::doc! { "updateUser": &instance.username, "pwd": new_password },
                )
                .await?;
        }
        DatabaseKind::Redis => {
            let command = format!(
                "CONFIG SET requirepass \"{}\"\n",
                redis_literal(new_password)
            );
            run_checked(
                &redis_binary(runtime, "redis-cli"),
                instance,
                &[
                    "-h".into(),
                    "127.0.0.1".into(),
                    "-p".into(),
                    instance.port.to_string(),
                    "--no-auth-warning".into(),
                ],
                Some(&command),
                Some(("REDISCLI_AUTH", old_password)),
            )
            .await?;
            write_redis_config(instance, new_password)?;
        }
    }
    Ok(())
}

pub async fn mongo_bootstrap(instance: &DbInstance, password: &str) -> Result<()> {
    let uri = format!(
        "mongodb://127.0.0.1:{}/admin?directConnection=true",
        instance.port
    );
    let database = mongodb::Client::with_uri_str(uri).await?.database("admin");
    let users = database
        .run_command(mongodb::bson::doc! {
            "usersInfo": { "user": &instance.username, "db": "admin" }
        })
        .await?;
    let exists = users
        .get_array("users")
        .map(|users| !users.is_empty())
        .unwrap_or(false);
    if exists {
        // 临时实例在创建用户后中断时，恢复初始化而不是重复 createUser。
        database
            .run_command(mongodb::bson::doc! {
                "updateUser": &instance.username,
                "pwd": password,
                "roles": [{"role": "root", "db": "admin"}]
            })
            .await?;
    } else {
        database
            .run_command(mongodb::bson::doc! {
                "createUser": &instance.username,
                "pwd": password,
                "roles": [{"role": "root", "db": "admin"}]
            })
            .await?;
    }
    Ok(())
}

pub async fn mongo_shutdown_bootstrap(instance: &DbInstance) {
    let uri = format!(
        "mongodb://127.0.0.1:{}/admin?directConnection=true",
        instance.port
    );
    if let Ok(client) = mongodb::Client::with_uri_str(uri).await {
        let _ = client
            .database("admin")
            .run_command(mongodb::bson::doc! { "shutdown": 1, "force": true })
            .await;
    }
}

pub async fn graceful_stop(instance: &DbInstance, runtime: &Path, password: &str) {
    let result = match instance.kind {
        DatabaseKind::Mysql => run_checked(
            &binary(runtime, "mysqladmin"),
            instance,
            &[
                "--protocol=TCP".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                "--user=root".into(),
                "shutdown".into(),
            ],
            None,
            Some(("MYSQL_PWD", password)),
        )
        .await
        .map(|_| ()),
        DatabaseKind::Mariadb => run_checked(
            &binary(runtime, "mariadb-admin"),
            instance,
            &[
                "--protocol=TCP".into(),
                "--host=127.0.0.1".into(),
                format!("--port={}", instance.port),
                "--user=root".into(),
                "shutdown".into(),
            ],
            None,
            Some(("MYSQL_PWD", password)),
        )
        .await
        .map(|_| ()),
        // 以下数据库没有独立的关闭命令，由上层的进程终止兜底完成。
        DatabaseKind::Milvus | DatabaseKind::Meilisearch | DatabaseKind::Influxdb => Ok(()),
        DatabaseKind::Postgres => run_checked(
            &binary(runtime, "pg_ctl"),
            instance,
            &[
                "-D".into(),
                instance.root.join("data").display().to_string(),
                "-m".into(),
                "fast".into(),
                "-w".into(),
                "stop".into(),
            ],
            None,
            None,
        )
        .await
        .map(|_| ()),
        DatabaseKind::Mongodb => {
            let uri = format!(
                "mongodb://{}:{}@127.0.0.1:{}/admin?directConnection=true",
                urlencoding(&instance.username),
                urlencoding(password),
                instance.port
            );
            match mongodb::Client::with_uri_str(uri).await {
                Ok(client) => client
                    .database("admin")
                    .run_command(mongodb::bson::doc! { "shutdown": 1, "force": true })
                    .await
                    .map(|_| ())
                    .map_err(Into::into),
                Err(error) => Err(error.into()),
            }
        }
        DatabaseKind::Redis => run_checked(
            &redis_binary(runtime, "redis-cli"),
            instance,
            &[
                "-h".into(),
                "127.0.0.1".into(),
                "-p".into(),
                instance.port.to_string(),
                "--no-auth-warning".into(),
                "SHUTDOWN".into(),
                "SAVE".into(),
            ],
            None,
            Some(("REDISCLI_AUTH", password)),
        )
        .await
        .map(|_| ()),
    };
    if let Err(error) = result {
        tracing::warn!("优雅停止失败，将终止进程：{}", redact(&error.to_string()));
    }
}

pub fn redact(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.to_lowercase().contains("password") || line.contains("pwd") {
                "[已脱敏的数据库输出]"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn normalized(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}
fn redis_literal(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn sql_literal(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}
fn urlencoding(value: &str) -> String {
    value
        .bytes()
        .flat_map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                vec![b]
            } else {
                format!("%{b:02X}").into_bytes()
            }
        })
        .map(char::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escapes_sql_strings() {
        assert_eq!(sql_literal("a'b"), "a\\'b");
    }
    #[test]
    fn redacts_password_lines() {
        assert_eq!(redact("ok\npassword=secret"), "ok\n[已脱敏的数据库输出]");
    }
}
