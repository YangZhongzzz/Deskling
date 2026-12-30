#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod anim;
mod autostart;
mod bubble;
mod config;
mod frame;
mod fullscreen;
mod geom;
mod pet;
mod settings;
mod sprite;
mod vendor;
#[cfg(windows)]
mod cursor;
#[cfg(windows)]
mod settings_win;
#[cfg(windows)]
mod window;

use sprite::{build_sprite, MAX_COLORS, SPRITE_GRID};

fn main() {
    let cfg = config::load_config();
    let base = build_sprite(
        include_bytes!("../assets/sprites/qingge.png"),
        SPRITE_GRID,
        MAX_COLORS,
    );

    #[cfg(windows)]
    {
        let font = bubble::load_font();
        window::run(cfg, base, font);
    }

    #[cfg(not(windows))]
    {
        let args: Vec<String> = std::env::args().collect();
        if args.get(1).map(String::as_str) == Some("--selfcheck") {
            let font = bubble::load_font();
            let display = sprite::scale_nearest(&base, cfg.scale);
            println!(
                "sprite: {}x{} (scale {})",
                display.width, display.height, cfg.scale
            );
            for line in &cfg.lines {
                let b = bubble::render_bubble(line, &font, cfg.scale);
                println!("bubble {:?}: {}x{}", line, b.width, b.height);
            }
            std::process::exit(0);
        }
        eprintln!("qingge-pet targets Windows; run with --selfcheck to verify assets.");
        std::process::exit(2);
    }
}
