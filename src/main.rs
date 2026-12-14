#![cfg_attr(not(any(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
mod command;
#[cfg(feature = "editor")]
mod editor;
mod game;
#[cfg(not(target_arch = "wasm32"))]
mod media;
mod menu;
mod prelude;
mod render;
mod ui;
mod util;

use ctl_client::Nertboard;
use ctl_context::Context;
use geng::prelude::*;

const FIXED_FPS: f64 = 60.0; // TODO: upgrade to 120 i think
const MAIN_MUSIC_VOLUME: f32 = 0.4;

const DISCORD_SERVER_URL: &str = "https://discord.gg/Aq9bTvSbFN";

#[derive(clap::Parser)]
struct Opts {
    #[clap(long)]
    log: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    #[command(subcommand)]
    command: Option<command::Command>,

    /// Faster loading screen.
    #[clap(long)]
    fast_load: bool,
    /// Skip intro screen.
    #[clap(long)]
    skip_intro: bool,
    /// Move through the level without player input.
    #[clap(long)]
    clean_auto: bool,
    /// Modified UI for recording showcase videos.
    #[clap(long)]
    showcase: bool,

    #[clap(flatten)]
    geng: geng::CliArgs,

    /// Version argument passed by itch or smth.
    #[cfg(feature = "itch")]
    #[clap(long)]
    v: Option<String>,
}

#[derive(geng::asset::Load, Deserialize, Clone)]
#[load(serde = "toml")]
pub struct Secrets {
    #[cfg(feature = "online")]
    leaderboard: LeaderboardSecrets,
}

#[cfg(feature = "online")]
#[derive(Deserialize, Clone)]
pub struct LeaderboardSecrets {
    url: String,
}

fn parse_args<T: clap::Parser>() -> T {
    match clap::Parser::try_parse_from(batbox::cli::get()) {
        Ok(opts) => opts,
        Err(err) => {
            #[cfg(target_arch = "wasm32")]
            panic!("Failed to parse launch arguments: {}", err);
            #[cfg(not(target_arch = "wasm32"))]
            err.exit();
        }
    }
}

struct MultiTarget {
    #[cfg(not(target_arch = "wasm32"))]
    file: std::fs::File,
}

impl MultiTarget {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            file: {
                let base = ctl_local::fs::base_path();
                std::fs::create_dir_all(&base)?;
                let log_path = base.join("run.log");
                println!("Setup logging to {:?}", log_path);
                std::fs::File::options()
                    .append(true)
                    .create(true)
                    .open(log_path)?
            },
        })
    }
}

impl std::io::Write for MultiTarget {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        #[cfg(not(target_arch = "wasm32"))]
        self.file.write(buf)?;

        std::io::stderr().write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        #[cfg(not(target_arch = "wasm32"))]
        self.file.flush()?;

        std::io::stderr().flush()?;

        Ok(())
    }
}

fn main() {
    geng::setup_panic_handler();

    let opts: Opts = parse_args();

    let log_target = if !cfg!(debug_assertions) {
        match MultiTarget::new() {
            Ok(target) => env_logger::Target::Pipe(Box::new(target)),
            Err(err) => {
                eprintln!("Logging to file is not available: {:?}", err);
                env_logger::Target::Stderr
            }
        }
    } else {
        eprintln!("(dev) Setup logging to stderr");
        env_logger::Target::Stderr
    };
    let mut builder = logger::builder();
    builder
        .filter_level(
            if let Some(level) = opts.log.as_deref().or(option_env!("LOG")) {
                match level {
                    "trace" => log::LevelFilter::Trace,
                    "debug" => log::LevelFilter::Debug,
                    "info" => log::LevelFilter::Info,
                    "warn" => log::LevelFilter::Warn,
                    "error" => log::LevelFilter::Error,
                    "off" => log::LevelFilter::Off,
                    _ => panic!("invalid log level string"),
                }
            } else if cfg!(debug_assertions) {
                log::LevelFilter::Debug
            } else {
                log::LevelFilter::Info
            },
        )
        .filter_module("calloop", log::LevelFilter::Debug)
        .filter_module("discord_presence", log::LevelFilter::Off)
        .target(log_target);
    logger::init_with(builder).expect("failed to init logger");

    log::info!("Running Close to Light {}", ctl_constants::GAME_VERSION);

    let game_options: ctl_logic::Options =
        preferences::load(ctl_logic::OPTIONS_STORAGE).unwrap_or_default();

    let mut options = geng::ContextOptions {
        window: geng::window::Options {
            fullscreen: true, //game_options.graphics.fullscreen,
            vsync: game_options.graphics.display.vsync,
            title: "Close to Light".to_string(),
            antialias: false,
            transparency: false,
            mouse_passthrough: false,
            size: None,
            auto_close: true,
            start_hidden: false,
        },
        ..default()
    };
    options.fixed_delta_time = 1.0 / FIXED_FPS;
    options.with_cli(&opts.geng);

    Geng::run_with(&options, move |geng| async move {
        let main = geng_main(geng, opts);

        #[cfg(not(target_arch = "wasm32"))]
        let main = async_compat::Compat::new(main);

        if let Err(err) = main.await {
            log::error!("{err:?}");
        }
    });
}

async fn geng_main(geng: Geng, opts: Opts) -> anyhow::Result<()> {
    let loading_assets: Rc<ctl_assets::LoadingAssets> =
        geng::asset::Load::load(geng.asset_manager(), &run_dir().join("assets"), &())
            .await
            .context("when loading assets")?;

    let load_everything = load_everything(geng.clone());

    #[allow(unused_mut)]
    let mut insta_load = opts.fast_load || opts.skip_intro;
    #[cfg(not(target_arch = "wasm32"))]
    {
        insta_load = insta_load || opts.command.is_some();
    }

    let loading_screen =
        menu::LoadingScreen::new(&geng, loading_assets, load_everything, insta_load).run();

    let (context, secrets, client) = loading_screen
        .await
        .ok_or_else(|| anyhow::Error::msg("loading screen failed"))??;

    #[cfg(not(target_arch = "wasm32"))]
    if let Some(command) = opts.command {
        command
            .execute(opts.showcase, context, secrets)
            .await
            .context("failed to execute the command")?;
        return Ok(());
    }

    let _ = secrets;

    // Main menu
    if opts.skip_intro {
        let leaderboard = ctl_local::Leaderboard::new(
            &geng,
            client.as_ref(),
            &context.local.fs,
            &context.achievements,
            context.get_options().account.auto_login,
        );
        let state = menu::LevelMenu::new(context, leaderboard, None, None, opts.showcase);
        geng.run_state(state).await;
    } else {
        let state = menu::SplashScreen::new(context, client.as_ref(), opts.showcase);
        geng.run_state(state).await;
    }

    Ok(())
}

async fn load_everything(
    geng: Geng,
) -> anyhow::Result<(Context, Option<Secrets>, Option<Arc<Nertboard>>)> {
    let manager = geng.asset_manager();

    let assets = ctl_assets::Assets::load(manager).await?;
    let assets = Rc::new(assets);

    let secrets: Option<Secrets> =
        match geng::asset::Load::load(manager, &run_dir().join("secrets.toml"), &()).await {
            Ok(secrets) => {
                log::debug!("Successfully loaded secrets.toml");
                Some(secrets)
            }
            Err(err) => {
                log::debug!("Failed to load secrets.toml: {err:?}");
                None
            }
        };
    #[allow(clippy::unnecessary_lazy_evaluations)]
    let secrets = secrets.or_else(|| {
        Some(Secrets {
            #[cfg(feature = "online")]
            leaderboard: LeaderboardSecrets {
                url: {
                    let url = option_env!("LEADERBOARD_URL");
                    if url.is_none() {
                        log::debug!(
                            "LEADERBOARD_URL environment variable is not set, launching offline"
                        );
                        return None;
                    }
                    log::debug!("Loaded LEADERBOARD_URL");
                    url?.to_string()
                },
            },
        })
    });

    #[allow(unused_mut)] // used with only some features
    let mut client: Option<Nertboard> = {
        #[cfg(not(feature = "online"))]
        {
            None
        }
        #[cfg(feature = "online")]
        secrets
            .as_ref()
            .map(|secrets| ctl_client::Nertboard::new(&secrets.leaderboard.url))
            .transpose()?
    };

    // TODO: parallel client.ping

    #[cfg(feature = "steam")]
    let steam = {
        let steam = ctl_context::connect_steam();
        #[cfg(feature = "online")]
        if let Some(steam) = &steam
            && let Some(client) = &mut client
        {
            client.connect_steam(steam.clone());
        }
        steam
    };

    let client = client.map(Arc::new);

    let fs = Rc::new(
        ctl_local::fs::Controller::new(&geng)
            .await
            .expect("failed to initialize file system"),
    );

    #[allow(unused_mut)] // used with only some features
    let mut context = Context::new(&geng, &assets, client.as_ref(), fs)
        .await
        .expect("failed to initialize context");

    #[cfg(feature = "steam")]
    if let Some(steam) = steam {
        context.connect_steam(steam.clone());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let discord = ctl_context::connect_discord();
        if let Some(discord) = discord {
            context.connect_discord(discord);
        }
    }

    Ok((context, secrets, client))
}
