//! Kjører selve programmet mot en lokal mock-server og sjekker JSON og exit-koder.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const BIN: &str = env!("CARGO_BIN_EXE_helsesjekker");

/// Midlertidig konfigurasjonsfil som slettes når den droppes.
struct TempConfig(PathBuf);

impl TempConfig {
    fn new(name: &str, contents: &str) -> Self {
        let file =
            std::env::temp_dir().join(format!("helsesjekker-{}-{name}.toml", std::process::id()));
        fs::write(&file, contents).unwrap();
        TempConfig(file)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for TempConfig {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Kjører programmet uten å blokkere tokio, slik at mock-serveren kan svare.
async fn run(args: Vec<String>) -> Output {
    tokio::task::spawn_blocking(move || Command::new(BIN).args(args).output().unwrap())
        .await
        .unwrap()
}

fn stdout_json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn config_for(url: &str, expected: u16) -> String {
    format!("timeout_ms = 2000\n\n[[targets]]\nurl = \"{url}\"\nexpected = {expected}\n")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn healthy_target_gives_exit_code_0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let config = TempConfig::new("healthy", &config_for(&server.uri(), 200));

    let output = run(vec![config.path().into()]).await;

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let json = stdout_json(&output);
    assert_eq!(json[0]["status"], "healthy");
    assert_eq!(json[0]["code"], 200);
    assert!(stderr(&output).contains("1 checked"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wrong_status_gives_exit_code_1() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let config = TempConfig::new("unhealthy", &config_for(&server.uri(), 200));

    let output = run(vec![config.path().into()]).await;

    assert_eq!(output.status.code(), Some(1));
    let json = stdout_json(&output);
    assert_eq!(json[0]["status"], "unhealthy");
    assert_eq!(json[0]["code"], 503);
    assert_eq!(json[0]["expected"], 200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unreachable_target_gives_exit_code_1() {
    // Port 1 er nesten aldri åpen lokalt
    let config = TempConfig::new("unreachable", &config_for("http://127.0.0.1:1", 200));

    let output = run(vec![config.path().into()]).await;

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout_json(&output)[0]["status"], "unreachable");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn redirect_is_followed_and_recorded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/old"))
        .respond_with(ResponseTemplate::new(301).insert_header("Location", "/new"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/new"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let config = TempConfig::new(
        "redirect",
        &config_for(&format!("{}/old", server.uri()), 200),
    );

    let output = run(vec![config.path().into()]).await;

    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let json = stdout_json(&output);
    assert_eq!(json[0]["status"], "healthy");
    assert_eq!(json[0]["redirects"][0]["code"], 301);
    assert!(
        json[0]["redirects"][0]["to"]
            .as_str()
            .unwrap()
            .ends_with("/new")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn missing_config_file_gives_exit_code_2() {
    let output = run(vec!["/finnes/ikke/targets.toml".into()]).await;

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("could not read config file"));
    assert!(output.stdout.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invalid_expected_gives_exit_code_2() {
    let config = TempConfig::new("invalid", &config_for("http://127.0.0.1:1", 7));

    let output = run(vec![config.path().into()]).await;

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("between 100 and 599"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_arguments_prints_usage_and_exit_code_2() {
    let output = run(vec![]).await;

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("Usage"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invalid_interval_gives_exit_code_2() {
    let output = run(vec!["--interval".into(), "0".into(), "targets.toml".into()]).await;

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--interval must be"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn help_prints_usage_and_exit_code_0() {
    let output = run(vec!["--help".into()]).await;

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("--interval"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn version_prints_the_package_version() {
    let output = run(vec!["--version".into()]).await;

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn interval_mode_prints_one_json_line_per_round() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let config = TempConfig::new("interval", &config_for(&server.uri(), 200));
    let config_path = config.path().to_string();

    // Les to linjer og stopp prosessen. Blokkerende kode må ut av tokio-trådene.
    let lines = tokio::task::spawn_blocking(move || {
        let mut child = Command::new(BIN)
            .args(["--interval", "1", &config_path])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();

        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut lines = Vec::new();
        for _ in 0..2 {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            lines.push(line);
        }

        child.kill().unwrap();
        child.wait().unwrap();
        lines
    })
    .await
    .unwrap();

    assert_eq!(lines.len(), 2);
    for line in &lines {
        let json: serde_json::Value = serde_json::from_str(line).expect("each line is JSON");
        assert_eq!(json[0]["status"], "healthy");
    }
}
