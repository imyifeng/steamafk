# SteamAFK

一个基于 Rust 的 Steam 挂时长工具。

## 使用方法

### 1. 构建

```powershell
cargo build --release
```

构建完成后，可执行文件位于：

`target/release/steamafk.exe`

### 2. 准备配置文件

在可执行文件同目录创建 `config.toml`：

```toml
appids = [730, 570]
```

也可以通过命令行传入 AppID，见下方参数说明。

### 3. 准备 Steam DLL

需要自行从任意已安装的 Steam 游戏目录获取 `steam_api64.dll`，并将其放在 `steamafk.exe` 同目录下，否则程序无法正常运行。

### 4. 运行

- 直接运行（读取 `config.toml`）：

```powershell
steamafk
```

- 指定 AppID（多个用逗号分隔）：

```powershell
steamafk -a 730,570
```

- 指定挂机时长（支持如 `30m`、`2h`）：

```powershell
steamafk -a 730,570 -t 2h30m10s
```

再次执行 `steamafk` 可停止当前后台挂机进程。

## 参数说明

- `-a, --appids`：指定要挂机的 AppID，多个值用逗号分隔。
- `-t, --time`：指定挂机时长；不传则持续运行，直到手动再次执行程序停止。

## 环境变量提示

建议将 `steamafk.exe` 所在目录加入系统环境变量 `PATH`，这样可以在任意目录直接输入 `steamafk` 使用。

## 声明

- 代码由 Gemini 3.1 Pro 编写。
- README 由 Cursor 编写。
