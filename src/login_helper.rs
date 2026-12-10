// Signs in through the crews-login helper, which shows Microsoft's sign-in page in its own
// window. It runs as a separate process because its webview needs the main thread that iced
// already owns. It saves the refresh token to the cache, where the login page picks it up.

use std::path::PathBuf;

use tokio::process::Command;

// Exit code crews-login uses when the window is closed before signing in
const CANCELLED_EXIT_CODE: i32 = 2;

#[derive(Debug, Clone)]
pub enum SignInFailure {
    Cancelled,
    Failed(String),
}

pub async fn sign_in() -> Result<(), SignInFailure> {
    let helper = helper_path();
    let output = Command::new(&helper)
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|e| SignInFailure::Failed(format!("Couldn't open the sign-in window ({}): {e}", helper.display())))?;

    match output.status.code() {
        Some(0) => Ok(()),
        Some(CANCELLED_EXIT_CODE) => Err(SignInFailure::Cancelled),
        _ => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let reason = stderr.lines().last().unwrap_or("The sign-in window exited unexpectedly");
            Err(SignInFailure::Failed(reason.to_string()))
        }
    }
}

// Next to the app's own binary: Crews.app/Contents/MacOS, or target/<profile> in a dev build.
// On Windows the helper is crews-login.exe.
fn helper_path() -> PathBuf {
    let name = format!("crews-login{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .map(|exe| exe.with_file_name(&name))
        .unwrap_or_else(|_| PathBuf::from(&name))
}
