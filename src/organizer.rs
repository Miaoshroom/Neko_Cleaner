// 保存原始桌面，随机分布图标到窗口覆盖区域
use std::fs;
use std::path::{Path, PathBuf};

use rand::Rng;

use crate::desktop_icons::{self, AppResult, IconPosition};

// 窗口在访达桌面坐标系中的近似矩形，限定图标随机落点
#[derive(Clone, Copy, Debug)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub struct DesktopOrganizer {
    // 备份固定放在项目根目录
    backup_path: PathBuf,
}

impl DesktopOrganizer {
    pub fn new() -> Self {
        Self {
            backup_path: Path::new(env!("CARGO_MANIFEST_DIR")).join("desktop_icon_positions.json"),
        }
    }

    pub fn organize(&self, rect: WindowRect) -> AppResult<()> {
        // 每次整理前先读取真实桌面位置
        let original_positions = desktop_icons::read_positions()?;
        self.save_backup_if_missing(&original_positions)?;

        // 生成窗口覆盖区域内的随机位置，再交给访达来移动
        let hidden_positions = randomize_under_window(&original_positions, rect);
        desktop_icons::move_icons(&hidden_positions)
    }

    pub fn restore_saved_positions(&self) -> AppResult<()> {
        // 没有备份直接跳过
        if !self.backup_path.exists() {
            return Ok(());
        }

        // 恢复成功后删除备份
        let data = fs::read(&self.backup_path)?;
        let positions: Vec<IconPosition> = serde_json::from_slice(&data)?;
        desktop_icons::move_icons(&positions)?;
        fs::remove_file(&self.backup_path)?;
        Ok(())
    }

    fn save_backup_if_missing(&self, positions: &[IconPosition]) -> AppResult<()> {
        // 已经有备份时不覆盖
        if self.backup_path.exists() {
            return Ok(());
        }

        // 先写临时文件再重命名
        let temp_path = self.backup_path.with_extension("json.tmp");
        fs::write(&temp_path, serde_json::to_vec_pretty(positions)?)?;
        fs::rename(temp_path, &self.backup_path)?;
        Ok(())
    }
}

fn randomize_under_window(positions: &[IconPosition], rect: WindowRect) -> Vec<IconPosition> {
    let mut rng = rand::thread_rng();

    // 避免图标中心跑出窗口外
    let icon_width = 84;
    let icon_height = 84;
    let padding = 14;

    // 保证随机范围始终有效
    let min_x = rect.x + padding;
    let min_y = rect.y + padding;
    let max_x = (rect.x + rect.width - icon_width).max(min_x);
    let max_y = (rect.y + rect.height - icon_height).max(min_y);

    positions
        .iter()
        .map(|position| IconPosition {
            path: position.path.clone(),
            x: rng.gen_range(min_x..=max_x),
            y: rng.gen_range(min_y..=max_y),
        })
        .collect()
}
