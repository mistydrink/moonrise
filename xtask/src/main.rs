use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const WASM_CRATE: &str = "moonrise-intro-web";
const WASM_FILE: &str = "moonrise_intro_web.wasm";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn run(cmd: &mut Command) -> Result<(), String> {
    eprintln!("> {cmd:?}");
    let status = cmd.status().map_err(|e| format!("{cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} failed with {status}"))
    }
}

fn cargo() -> Command {
    Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn locked_version(name: &str) -> Result<String, String> {
    let lock = fs::read_to_string(root().join("Cargo.lock")).map_err(|e| e.to_string())?;
    let mut lines = lock.lines();
    while let Some(l) = lines.next() {
        if l == format!("name = \"{name}\"") {
            if let Some(v) = lines.next().and_then(|v| v.strip_prefix("version = \"")) {
                return Ok(v.trim_end_matches('"').to_string());
            }
        }
    }
    Err(format!("{name} not in Cargo.lock"))
}

fn ensure_bindgen() -> Result<PathBuf, String> {
    let want = locked_version("wasm-bindgen")?;
    let tools = root().join("target").join("tools");
    let bin = tools.join("bin").join(exe("wasm-bindgen"));
    let current = Command::new(&bin)
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    if !current.contains(&want) {
        run(cargo()
            .args([
                "install",
                "--locked",
                "wasm-bindgen-cli",
                "--version",
                &want,
                "--root",
            ])
            .arg(&tools))?;
    }
    Ok(bin)
}

fn build_web(release: bool) -> Result<(), String> {
    let r = root();
    let mut c = cargo();
    c.current_dir(&r).args([
        "build",
        "-p",
        WASM_CRATE,
        "--target",
        "wasm32-unknown-unknown",
    ]);
    if release {
        c.arg("--release");
    }
    run(&mut c)?;
    let profile = if release { "release" } else { "debug" };
    let wasm = r
        .join("target/wasm32-unknown-unknown")
        .join(profile)
        .join(WASM_FILE);
    let out = r.join("apps/web/www/pkg");
    let _ = fs::remove_dir_all(&out);
    run(Command::new(ensure_bindgen()?)
        .arg(&wasm)
        .args(["--target", "web", "--no-typescript", "--out-dir"])
        .arg(&out))?;
    let bg = out.join("moonrise_intro_web_bg.wasm");
    if release && Command::new("wasm-opt").arg("--version").output().is_ok() {
        run(Command::new("wasm-opt")
            .args([
                "-Oz",
                "--enable-bulk-memory",
                "--enable-nontrapping-float-to-int",
                "-o",
            ])
            .arg(&bg)
            .arg(&bg))?;
    }
    let size = fs::metadata(&bg).map(|m| m.len()).unwrap_or(0);
    eprintln!("wasm: {} KiB", size / 1024);
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let dest = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), &dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn build_pages() -> Result<(), String> {
    build_web(true)?;
    let r = root();
    let out = r.join("target/pages");
    let _ = fs::remove_dir_all(&out);
    copy_dir(&r.join("apps/web/www"), &out)?;
    fs::copy(r.join("apps/web/demo.txt"), out.join("demo.txt")).map_err(|e| e.to_string())?;
    copy_dir(&r.join("apps/web/demo"), &out.join("data"))?;
    let support = env::var("MOONRISE_SUPPORT_EMAIL")
        .map_err(|_| "set MOONRISE_SUPPORT_EMAIL for the support links".to_string())?;
    if !support.contains('@') || support.contains(['<', '>', '"', ' ']) {
        return Err("MOONRISE_SUPPORT_EMAIL is not an email".into());
    }
    for entry in fs::read_dir(&out).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|x| x == "html") {
            let html = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            fs::write(&path, html.replace("__SUPPORT_EMAIL__", &support))
                .map_err(|e| e.to_string())?;
        }
    }
    for page in ["app.html", "index.html"] {
        let file = out.join(page);
        let html = fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let html = html.replacen(
            "<html lang=\"en\"",
            "<html lang=\"en\" data-mode=\"demo\"",
            1,
        );
        fs::write(&file, html).map_err(|e| e.to_string())?;
    }
    let csp = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'";
    let headers = format!(
        "/*\n  Content-Security-Policy: {csp}\n  X-Content-Type-Options: nosniff\n  Referrer-Policy: no-referrer\n  Cache-Control: no-cache\n"
    );
    fs::write(out.join("_headers"), headers).map_err(|e| e.to_string())?;
    eprintln!("pages: {}", out.display());
    Ok(())
}

fn server_bin() -> PathBuf {
    root().join("server").join("bin").join(exe("moonrise"))
}

fn build_server() -> Result<(), String> {
    run(Command::new("go")
        .current_dir(root().join("server"))
        .args(["build", "-trimpath", "-o"])
        .arg(server_bin())
        .arg("./cmd/moonrise"))
}

fn build_desktop(release: bool) -> Result<(), String> {
    let mut c = cargo();
    c.current_dir(root())
        .args(["build", "-p", "moonrise-desktop"]);
    if release {
        c.arg("--release");
    }
    run(&mut c)
}

fn check() -> Result<(), String> {
    let r = root();
    build_web(true)?;
    run(cargo().current_dir(&r).args(["fmt", "--all", "--check"]))?;
    run(cargo().current_dir(&r).args([
        "clippy",
        "--workspace",
        "--exclude",
        "moonrise-desktop",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]))?;
    run(cargo()
        .current_dir(&r)
        .args(["test", "--workspace", "--exclude", "moonrise-desktop"]))?;
    let s = r.join("server");
    run(Command::new("go").current_dir(&s).args(["vet", "./..."]))?;
    run(Command::new("go").current_dir(&s).args(["test", "./..."]))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let desktop = has("--desktop");
    let release = !has("--debug");
    let result = match args.first().map(String::as_str) {
        Some("build") => build_web(release)
            .and_then(|_| build_server())
            .and_then(|_| {
                if desktop {
                    build_desktop(release)
                } else {
                    Ok(())
                }
            }),
        Some("web") => build_web(release),
        Some("pages") => build_pages(),
        Some("check") => check(),
        Some("dev") => build_web(release)
            .and_then(|_| build_server())
            .and_then(|_| {
                let www = root().join("apps/web/www");
                let mut server = Command::new(server_bin());
                server.arg("-dev").arg("-web").arg(&www);
                if desktop {
                    let mut child = server.spawn().map_err(|e| e.to_string())?;
                    let r = build_desktop(false).and_then(|_| {
                        run(cargo()
                            .current_dir(root())
                            .args(["run", "-p", "moonrise-desktop"]))
                    });
                    let _ = child.kill();
                    r
                } else {
                    run(&mut server)
                }
            }),
        _ => {
            eprintln!("usage: cargo xtask <build|web|pages|dev|check> [--desktop] [--debug]");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
