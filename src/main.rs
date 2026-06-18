mod desktop_icons;
mod macos;
mod organizer;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use organizer::{DesktopOrganizer, WindowRect};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    // 创建主窗口和整理器
    let app = AppWindow::new()?;
    let organizer = Rc::new(DesktopOrganizer::new());

    let tidy_has_run = Rc::new(Cell::new(false));

    // 启动时检测 Option，如果按下就恢复
    if macos::option_key_is_down() {
        if let Err(error) = organizer.restore_saved_positions() {
            eprintln!("restore skipped: {error}");
        }
    }

    app.on_tidy({
        let app_weak = app.as_weak();
        let organizer = Rc::clone(&organizer);
        let tidy_has_run = Rc::clone(&tidy_has_run);

        move || {
            // 标记整理已经启动，后续窗口移动监听才会开始
            tidy_has_run.set(true);
            let Some(app) = app_weak.upgrade() else {
                return;
            };

            // 点击按钮时立即按当前窗口位置重新分布图标
            if let Err(error) = organize_for_window(&organizer, &app.window()) {
                eprintln!("tidy failed: {error}");
            }
        }
    });

    // 保留计时器句柄，避免监听器被提前释放
    let _position_timer = watch_window_position(app.as_weak(), organizer, tidy_has_run);
    app.run()
}

// 把 Slint 窗口转换成矩形信息
fn organize_for_window(
    organizer: &DesktopOrganizer,
    window: &slint::Window,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    organizer.organize(window_rect(window))
}

fn window_rect(window: &slint::Window) -> WindowRect {
    // Slint 返回的是物理像素，Finder 桌面坐标更接近逻辑点，需要按缩放因子换算
    // 不知道，ai写的
    let position = window.position();
    let size = window.size();
    let scale_factor = window.scale_factor().max(1.0);

    WindowRect {
        x: physical_to_logical(position.x, scale_factor),
        y: physical_to_logical(position.y, scale_factor),
        width: physical_to_logical(size.width as i32, scale_factor),
        height: physical_to_logical(size.height as i32, scale_factor),
    }
}

// Retina 下物理像素会比逻辑点更大，四舍五入
fn physical_to_logical(value: i32, scale_factor: f32) -> i32 {
    ((value as f32) / scale_factor).round() as i32
}

// 监听窗口位置变化
fn watch_window_position(
    app_weak: slint::Weak<AppWindow>,
    organizer: Rc<DesktopOrganizer>,
    tidy_has_run: Rc<Cell<bool>>,
) -> slint::Timer {
    let timer = slint::Timer::default();
    let last_position = Rc::new(RefCell::new(None::<(i32, i32)>));
    let last_change = Rc::new(RefCell::new(None::<Instant>));

    // 高频移动时只记录最新位置
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(180),
        move || {
            // 没点过按钮前不碰桌面
            if !tidy_has_run.get() {
                return;
            }

            let Some(app) = app_weak.upgrade() else {
                return;
            };

            let window = app.window();
            let rect = window_rect(&window);
            let current_position = (rect.x, rect.y);

            let mut last_position = last_position.borrow_mut();
            let mut last_change = last_change.borrow_mut();

            // 位置变化时只更新时间戳，真正整理动作留到防抖结束
            if last_position.as_ref() != Some(&current_position) {
                *last_position = Some(current_position);
                *last_change = Some(Instant::now());
                return;
            }

            let Some(changed_at) = *last_change else {
                return;
            };

            // 防抖时间未到说明在乱拖等一下
            if changed_at.elapsed() < Duration::from_millis(320) {
                return;
            }

            *last_change = None;
            if let Err(error) = organizer.organize(rect) {
                eprintln!("tidy after move failed: {error}");
            }
        },
    );

    timer
}
