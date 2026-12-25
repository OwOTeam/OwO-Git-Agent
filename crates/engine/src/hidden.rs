//! Programs of the console that nobody should see.

use std::process::Command;

/// Windows opens a window for every program of the console, unless it is told
/// not to: the service has no console that they could share. With this, they
/// and everything they start themselves stay invisible. Other systems do not
/// have such windows.
pub fn hide(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
