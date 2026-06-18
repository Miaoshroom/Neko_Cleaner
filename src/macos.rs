// 专门用于检测启动时是否按住 Option
#[cfg(target_os = "macos")]
pub fn option_key_is_down() -> bool {
    // 使用系统级按键状态检测，启动时按住 Option 就能触发隐藏恢复入口
    // 在修饰键状态里的第 19 位代表 Option 键是否被按下，这位置是 1 就说明按着
    const EVENT_SOURCE_STATE_COMBINED_SESSION: i32 = 0;
    const EVENT_FLAG_MASK_ALTERNATE: u64 = 1 << 19;

    // 只读
    unsafe {
        // CGEventSourceFlagsState 是苹果 Core Graphics 框架里的函数，传入参数 0 就会返回一个 64 位的数代表当前修时间的状态
        // 和上面第 19 位变成 1 的数比一下，如果按位与不是 0 说明修饰键确实被按着
        CGEventSourceFlagsState(EVENT_SOURCE_STATE_COMBINED_SESSION) & EVENT_FLAG_MASK_ALTERNATE
            != 0
    }
}

#[cfg(not(target_os = "macos"))]
pub fn option_key_is_down() -> bool {
    // 如果你非要在 mac 以外的电脑上用估计不行。。
    false
}

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    // Core Graphics 提供当前会话的修饰键状态，返回值按位包含 Option 标记
    fn CGEventSourceFlagsState(state_id: i32) -> u64;
}
