mod args;
mod assets;
#[cfg(target_os = "macos")]
mod drag;
mod error;
mod extract;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
mod native;
mod server;
mod window;

use error::AppError;
use std::io::Write as _;
#[cfg(not(target_os = "macos"))]
use std::process::{Command, Stdio};

fn main() -> Result<(), AppError> {
    // `mcp` runs the stdio bridge and exits: no window, asset extraction or server bind.
    if let Some(rest) = args::mcp_args(std::env::args()) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        std::process::exit(runtime.block_on(fluid_mcp::run_cli(rest)));
    }

    let Some(options) = args::parse(std::env::args())? else {
        println!("{}", args::HELP);
        return Ok(());
    };

    let web_dir = extract::extract()?;
    if assets::all().is_empty() {
        eprintln!("fluid-coding: no embedded web assets; build apps/web before packaging");
    }

    // SAFETY: setup is single-threaded; no server task or request handler exists yet.
    unsafe { std::env::set_var("FLUID_WEB_DIST", &web_dir) };
    if let Some(workspace) = &options.workspace {
        // The server reads this when building AppState/SetupContext; it must happen before demo_app.
        unsafe { std::env::set_var("FLUID_WORKSPACE", workspace) };
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    // `demo_app` spawns background tasks (autowork queue), which needs a Tokio context on this thread.
    let _runtime_context = runtime.enter();
    let bound = runtime.block_on(server::bind(options.port))?;
    // Built after the bind: the origin policy needs the port actually bound, not the requested one.
    let app = fluid_server::demo_app(bound.port)?;
    let url = format!("http://127.0.0.1:{}", bound.port);
    // Agent CLIs read this when the server injects the loopback OTLP endpoint. It is set after the
    // port fallback is resolved and before any agent can be spawned by a request.
    // SAFETY: no request handler or spawned agent exists yet.
    unsafe { std::env::set_var("FLUID_OTLP_PORT", bound.port.to_string()) };

    if options.print_url {
        println!("{url}");
    } else {
        println!("fluid-coding: {url}");
        println!("fluid-coding: press Ctrl-C to stop");
    }
    std::io::stdout().flush()?;

    if window::requested(options.clone()) {
        #[cfg(target_os = "macos")]
        {
            return native::run(&url, app, bound, &runtime);
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        if options.open {
            open_browser(&url);
        }
    }

    runtime.block_on(async {
        axum::serve(bound.listener, app)
            .with_graceful_shutdown(server::shutdown_signal())
            .await?;
        Ok(())
    })
}

#[cfg(not(target_os = "macos"))]
fn open_browser(url: &str) {
    match Command::new("xdg-open")
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => {}
        Err(error) => eprintln!("fluid-coding: could not launch xdg-open: {error}"),
    }
}
