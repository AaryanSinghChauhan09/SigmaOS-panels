//! panels — SigmaOS panel/bar manager.
//!
//! Usage:
//!   panels list [file]              List panels and their modules
//!   panels show <name> [file]       Show one panel's config
//!   panels modules <name> [file]    List module names in layout order
//!   panels set-position <name> <pos> [file]
//!                                   Update a panel's position (writes file)
//!   panels default-paths            Show config search paths
//!
//! Default file: first existing of the XDG candidates, else
//! ~/.config/hypr/panels.json.

use sigmaos_panels::panel::{self, BarConfig};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

fn resolve_path(args: &[String], idx: usize) -> PathBuf {
    if let Some(p) = args.get(idx) {
        return PathBuf::from(p);
    }
    panel::default_paths()
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| {
            std::env::var("HOME")
                .map(|h| PathBuf::from(h).join(".config/hypr/panels.json"))
                .unwrap_or_else(|_| PathBuf::from("panels.json"))
        })
}

fn emit(s: &str) -> ExitCode {
    let mut out = std::io::stdout().lock();
    match out.write_all(s.as_bytes()).and_then(|_| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("panels: write failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ! {
    eprintln!("usage: panels list|show|modules|set-position|default-paths [args]");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { usage() };

    match cmd.as_str() {
        "default-paths" => {
            let mut s = String::new();
            for p in panel::default_paths() {
                s.push_str(&format!("{}\n", p.display()));
            }
            emit(&s)
        }
        "list" => {
            let path = resolve_path(&args, 1);
            match BarConfig::load(&path) {
                Ok(cfg) => {
                    let mut s = String::new();
                    for (name, p) in cfg.enabled_panels() {
                        s.push_str(&format!(
                            "{}\tpos={}\th={}\tmodules={}\n",
                            name,
                            p.position,
                            p.height,
                            p.module_count()
                        ));
                    }
                    s.push_str(&format!(
                        "# {} panel(s) from {}\n",
                        cfg.panels.len(),
                        path.display()
                    ));
                    emit(&s)
                }
                Err(e) => {
                    eprintln!("panels: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "show" => {
            let Some(name) = args.get(1) else { usage() };
            let path = resolve_path(&args, 2);
            match BarConfig::load(&path).and_then(|c| c.panel(name).cloned().map(|p| (c, p))) {
                Ok((_, p)) => match serde_json::to_string_pretty(&p) {
                    Ok(j) => emit(&format!("{j}\n")),
                    Err(e) => {
                        eprintln!("panels: {e}");
                        ExitCode::FAILURE
                    }
                },
                Err(e) => {
                    eprintln!("panels: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "modules" => {
            let Some(name) = args.get(1) else { usage() };
            let path = resolve_path(&args, 2);
            match BarConfig::load(&path).and_then(|c| {
                c.panel(name)
                    .map(|p| p.modules().map(str::to_string).collect::<Vec<_>>())
            }) {
                Ok(mods) => {
                    let mut s = String::new();
                    for m in mods {
                        s.push_str(&m);
                        s.push('\n');
                    }
                    emit(&s)
                }
                Err(e) => {
                    eprintln!("panels: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "set-position" => {
            let (Some(name), Some(pos)) = (args.get(1), args.get(2)) else {
                usage()
            };
            let path = resolve_path(&args, 3);
            match BarConfig::load(&path) {
                Ok(mut cfg) => {
                    let p = match panel::Position::parse(pos) {
                        Ok(p) => p,
                        Err(e) => {
                            eprintln!("panels: {e}");
                            return ExitCode::FAILURE;
                        }
                    };
                    let key = if cfg.panels.contains_key(name) {
                        name.clone()
                    } else if cfg.panels.contains_key("default") {
                        "default".to_string()
                    } else {
                        eprintln!("panels: no panel '{name}'");
                        return ExitCode::FAILURE;
                    };
                    let panel = cfg.panels.get_mut(&key).expect("key checked");
                    panel.position = p;
                    match cfg
                        .to_json()
                        .and_then(|j| std::fs::write(&path, j).map_err(panel::PanelError::from))
                    {
                        Ok(()) => {
                            println!("{} position = {p}", name);
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            eprintln!("panels: {e}");
                            ExitCode::FAILURE
                        }
                    }
                }
                Err(e) => {
                    eprintln!("panels: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => usage(),
    }
}
