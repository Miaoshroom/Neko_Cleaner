// 访达交互层
use std::fmt::Write as _;
use std::io::Write;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

pub type AppResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

// 记录单个桌面项目的文件路径和 Finder 桌面坐标
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct IconPosition {
    pub path: String,
    pub x: i32,
    pub y: i32,
}

pub fn read_positions() -> AppResult<Vec<IconPosition>> {
    // 通过访达读取桌面项目
    let output = run_osascript(
        r#"
set oldDelimiters to AppleScript's text item delimiters
set outputLines to {}

tell application "Finder"
    set desktopItems to every item of desktop
    repeat with desktopItem in desktopItems
        set itemPath to POSIX path of (desktopItem as alias)
        set itemPosition to desktop position of desktopItem
        set itemX to item 1 of itemPosition
        set itemY to item 2 of itemPosition
        set end of outputLines to itemPath & tab & itemX & tab & itemY
    end repeat
end tell

set AppleScript's text item delimiters to linefeed
set outputText to outputLines as text
set AppleScript's text item delimiters to oldDelimiters
return outputText
"#,
    )?;

    // AppleScript 输出使用制表符分隔，Rust 侧再转成结构化数据
    let positions = output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(parse_position_line)
        .collect();

    Ok(positions)
}

pub fn move_icons(positions: &[IconPosition]) -> AppResult<()> {
    // 桌面没东西直接返回
    if positions.is_empty() {
        return Ok(());
    }

    // 每个图标移动都包在 try 中，单个文件失效时不影响别的
    let mut script = String::from("tell application \"Finder\"\n");
    for position in positions {
        writeln!(
            script,
            "try\n  set desktop position of (POSIX file {} as alias) to {{{}, {}}}\nend try",
            applescript_string(&position.path),
            position.x,
            position.y
        )?;
    }
    script.push_str("end tell\n");

    run_osascript(&script).map(|_| ())
}

fn parse_position_line(line: &str) -> Option<IconPosition> {
    let mut parts = line.rsplitn(3, '\t');
    let y = parts.next()?.parse().ok()?;
    let x = parts.next()?.parse().ok()?;
    let path = parts.next()?.to_owned();

    Some(IconPosition { path, x, y })
}

fn run_osascript(script: &str) -> AppResult<String> {
    let mut child = Command::new("/usr/bin/osascript")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut stdin = child.stdin.take().ok_or("failed to open osascript stdin")?;
    stdin.write_all(script.as_bytes())?;
    drop(stdin);

    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("osascript failed: {stderr}").into());
    }

    Ok(String::from_utf8(output.stdout)?)
}

fn applescript_string(value: &str) -> String {
    // AppleScript 字符串需要手动转义反斜杠和双引号，避免路径破坏脚本结构
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            _ => escaped.push(ch),
        }
    }
    escaped.push('"');
    escaped
}
