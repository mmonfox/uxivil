use std::path::PathBuf;
use std::process::ExitCode;

use uxivil_shell::sim::{diff, script, Options, Sim};

const USAGE: &str = "usage:\n  uxivil-sim <script> [--out DIR] [--scale N] [--anim-scale N] [--position top|bottom] [--theme dark|light] [--accent violet|blue|green|amber|pink|lime] [--unpinned] [--no-locker] [--tiles a,b,-c] [--blocks a,b]\n  uxivil-sim diff <a.png> <b.png>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("-h") | Some("--help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("diff") => match diff_pair(&args[1..]) {
            Ok(text) => {
                println!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
        Some(_) => match play(&args) {
            Ok(n) => {
                println!("{n} shots written");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        },
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

fn diff_pair(args: &[String]) -> Result<String, String> {
    let [a, b] = args else { return Err(USAGE.into()) };
    let left = diff::load(std::path::Path::new(a))?;
    let right = diff::load(std::path::Path::new(b))?;
    Ok(diff::compare(&left, &right)?.describe())
}

fn play(args: &[String]) -> Result<usize, String> {
    let mut options = Options::default();
    let mut out = PathBuf::from("target/sim");
    let mut path: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--out" => out = PathBuf::from(it.next().ok_or("--out needs a directory")?),
            "--scale" => options.scale = it.next().ok_or("--scale needs a number")?.parse().map_err(|_| "--scale needs a number")?,
            "--anim-scale" => options.anim_scale = it.next().ok_or("--anim-scale needs a number")?.parse().map_err(|_| "--anim-scale needs a number")?,
            "--unpinned" => options.pinned = false,
            "--no-locker" => options.lock = false,
            "--position" => options.position = it.next().ok_or("--position needs top or bottom")?.clone(),
            "--theme" => options.theme = it.next().ok_or("--theme needs dark or light")?.clone(),
            "--accent" => options.accent = it.next().ok_or("--accent needs an accent name")?.clone(),
            "--tiles" => options.tiles = it.next().ok_or("--tiles needs a comma-separated list")?.split(',').map(str::to_string).collect(),
            "--blocks" => options.blocks = it.next().ok_or("--blocks needs a comma-separated list")?.split(',').map(str::to_string).collect(),
            "--island" => options.island = it.next().ok_or("--island needs a comma-separated list")?.split(',').map(str::to_string).collect(),
            "--board" => {
                let spec = it.next().ok_or("--board needs name=list, as in board3=volume,-mic")?;
                let (name, list) = spec.split_once('=').ok_or("--board needs name=list")?;
                let n = uxivil_model::pill_items::PillItem::parse(name).and_then(|i| i.dash()).ok_or("--board names a dashboard, as in board2")?;
                options.boards.push((n, list.split(',').map(str::to_string).collect()));
            }
            other if other.starts_with("--") => return Err(format!("unknown flag {other}")),
            other => path = Some(PathBuf::from(other)),
        }
    }
    let path = path.ok_or(USAGE)?;
    let source = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut sim = Sim::new(&options);
    let run = script::run(&mut sim, &source, &out)?;
    for shot in &run.shots {
        println!("{}", shot.display());
    }
    Ok(run.shots.len())
}
