use clap::Parser;
use duration_str::parse;
use libloading::{Library, Symbol};
use serde::Deserialize;
use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{self, Command},
    thread,
    time::Duration,
};
use sysinfo::{ProcessesToUpdate, System};

#[derive(Parser, Debug)]
#[command(author, version, about = "Steam AFK Idler in Rust")]
struct Args {
    #[arg(short, long)]
    time: Option<String>,

    #[arg(short = 'a', long, value_delimiter = ',')]
    appids: Option<Vec<u32>>,

    #[arg(long, hide = true)]
    daemon: bool,

    #[arg(long, hide = true)]
    worker: Option<u32>,
}

#[derive(Deserialize)]
struct Config {
    appids: Vec<u32>,
}

const CONFIG_FILE: &str = "config.toml";
const DLL_NAME: &str = "steam_api64.dll";
const LOG_FILE: &str = "steamafk_error.log";

// 获取当前可执行文件路径，用于定位工作目录和拉起子进程。
fn get_exe_path() -> PathBuf {
    env::current_exe().expect("无法获取当前程序路径")
}

fn main() {
    // 固定工作目录到 exe 所在目录，确保读取配置和 DLL 的相对路径稳定。
    let exe_dir = get_exe_path().parent().unwrap().to_path_buf();
    let _ = env::set_current_dir(&exe_dir);

    let args = Args::parse();

    // worker 模式：只负责单个 AppID 的 Steam API 初始化与保活。
    if let Some(appid) = args.worker {
        if let Err(e) = run_worker(appid) {
            let msg = format!("Worker [{}] 崩溃: {:#?}\n", appid, e);
            let _ = fs::write(LOG_FILE, msg);
        }
        return;
    }

    // 再次执行同一程序时，优先作为“停止指令”清理已有后台实例。
    if kill_existing_instances() {
        println!("✅ 挂机已停止，所有后台进程已清理！");
        return; 
    }

    // 首次前台启动时拉起无窗口 daemon，自身立即退出。
    if !args.daemon {
        spawn_daemon();
        return;
    }

    if let Err(e) = run_daemon_manager(args) {
        let msg = format!("Daemon 崩溃: {:#?}\n", e);
        let _ = fs::write(LOG_FILE, msg);
    }
}

fn kill_existing_instances() -> bool {
    let mut sys = System::new_all();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    
    let current_pid = process::id();
    let current_exe = get_exe_path();
    let mut killed_any = false;

    // 通过“同一可执行文件路径”识别旧实例，避免误杀其他进程。
    for (pid, process) in sys.processes() {
        if pid.as_u32() != current_pid {
            if let Some(exe_path) = process.exe() {
                if exe_path == current_exe {
                    process.kill();
                    killed_any = true;
                }
            }
        }
    }
    killed_any
}

fn spawn_daemon() {
    let mut args = std::env::args().collect::<Vec<_>>();
    args.push("--daemon".to_string());

    // Windows 下以无窗口方式重启自己，进入后台守护模式。
    match Command::new(get_exe_path())
        .args(&args[1..])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .current_dir(get_exe_path().parent().unwrap())
        .spawn()
    {
        Ok(_) => println!("🚀 挂机程序已在后台启动！再次输入 steamafk 即可停止。"),
        Err(e) => eprintln!("❌ 无法启动后台进程: {}", e),
    }
}

fn run_daemon_manager(args: Args) -> anyhow::Result<()> {
    // AppID 来源优先级：命令行 > config.toml。
    let appids = if let Some(ids) = args.appids {
        ids
    } else {
        let config_str = fs::read_to_string(CONFIG_FILE)
            .map_err(|e| anyhow::anyhow!("读取 config.toml 失败: {}", e))?;
        let config: Config = toml::from_str(&config_str)
            .map_err(|e| anyhow::anyhow!("解析 config.toml 失败: {}", e))?;
        config.appids
    };

    if appids.is_empty() {
        return Err(anyhow::anyhow!("没有提供任何 AppID！"));
    }

    // 可选挂机时长；未提供则无限期运行，直到外部再次执行程序触发清理。
    let duration = args.time.map(|t| parse(&t).unwrap_or(Duration::from_secs(0)));

    let mut worker_processes = Vec::new();

    // 每个 AppID 启动一个独立 worker 进程，互不影响。
    for appid in appids {
        let child = Command::new(get_exe_path())
            .arg("--worker")
            .arg(appid.to_string())
            .env("SteamAppId", appid.to_string()) 
            .creation_flags(0x08000000)
            .spawn()?;
        
        worker_processes.push(child);
    }

    if let Some(d) = duration {
        // 定时模式：到点后主动结束所有 worker。
        thread::sleep(d);
        for mut child in worker_processes {
            let _ = child.kill();
        }
    } else {
        // 常驻模式：daemon 仅保活，不做额外逻辑。
        loop { thread::sleep(Duration::from_secs(60)); }
    }

    Ok(())
}

fn run_worker(appid: u32) -> anyhow::Result<()> {
    unsafe {
        // worker 在当前目录加载 steam_api64.dll 并调用 SteamAPI_Init。
        let dll_path = env::current_dir()?.join(DLL_NAME);
        let lib = Library::new(&dll_path)
            .map_err(|e| anyhow::anyhow!("[{}] 加载 steam_api64.dll 失败: {}", appid, e))?;
            
        let steam_init: Symbol<unsafe extern "C" fn() -> bool> = lib.get(b"SteamAPI_Init")
            .map_err(|e| anyhow::anyhow!("[{}] 找不到 SteamAPI_Init: {}", appid, e))?;
                    
        if (steam_init)() {
            // 初始化成功后保持进程存活，即可维持“游戏中”状态。
            loop {
                thread::sleep(Duration::from_secs(10));
            }
        } else {
            return Err(anyhow::anyhow!("[{}] SteamAPI_Init 返回 false", appid));
        }
    }
}