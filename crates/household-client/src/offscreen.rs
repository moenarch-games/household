//! Pictures without a window, to look at what a change does and for the README:
//! `cargo run --release -p household-client -- --screenshot day.png --at 1:18:30 --select Ines`.

use crate::files::Ask;
use crate::game::Game;
use crate::gpu::Gpu;
use crate::hud::{Press, Shelf, Tool};
use crate::stage::Walls;
use household_sim::person::{DAY, HOUR, MINUTE};
use render_engine::glam::{Vec2, Vec3};
use std::path::{Path, PathBuf};

/// The command line.
#[derive(Default)]
pub struct Args {
    screenshot: PathBuf,
    /// The step of the game's time to look at.
    at: Option<u64>,
    /// Or the first moment somebody is seen doing this.
    until: Option<String>,
    size: Option<(u32, u32)>,
    look: Option<Vec2>,
    distance: f32,
    turn: f32,
    pitch: f32,
    select: Option<String>,
    /// What the selected person is told to do, one after the other, in the menu's words.
    tell: Vec<String>,
    walls: Option<Walls>,
    /// Files to bring along: pictures or a home.
    files: Vec<PathBuf>,
    /// Where a brought picture is hung: a point on the lot, at a wall.
    hang: Option<Vec2>,
    /// A wall being drawn in build mode, from corner to corner.
    wall: Option<(Vec2, Vec2)>,
    /// A piece in the hand, and where it is held.
    hold: Option<(String, Vec2)>,
    /// A press on the lot, to see what is offered there.
    click: Option<Vec3>,
    bare: bool,
    open: Vec<String>,
    /// Minutes that pass after somebody was told something.
    after: u64,
    write: bool,
}

const USAGE: &str = "usage: household-client [--screenshot FILE [--at DAY:HOUR:MINUTE] [--until WORDS] \
    [--size WxH] [--look X,Y] [--distance M] [--turn DEGREES] [--pitch DEGREES] [--select NAME] \
    [--tell WORDS]... [--after MINUTES] [--walls cut|up|down] [--file PICTURE|HOME]... [--hang X,Y] [--wall X,Y:X,Y] [--hold KIND:X,Y] \
    [--click X,Y,Z] [--open help|files|purse|life|work|circles]... [--no-panels] [--write-home]]";

fn list(text: &str) -> Option<Vec<f32>> {
    text.split(',').map(|part| part.parse().ok()).collect()
}

fn pair(text: &str) -> Option<Vec2> {
    <[f32; 2]>::try_from(list(text)?).ok().map(Vec2::from)
}

impl Args {
    /// Nothing without `--screenshot`: the game is played in a window then.
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<Self>, String> {
        let mut parsed = Self {
            distance: 24.0,
            turn: 0.42,
            pitch: 0.86,
            ..Self::default()
        };
        let mut any = false;
        while let Some(name) = args.next() {
            any = true;
            match name.as_str() {
                "--no-panels" => parsed.bare = true,
                "--write-home" => parsed.write = true,
                _ => {
                    let value = args.next().ok_or(USAGE)?;
                    parsed.take(&name, &value).ok_or(USAGE)?;
                }
            }
        }
        match (any, parsed.screenshot.as_os_str().is_empty()) {
            (false, _) => Ok(None),
            (true, true) => Err(USAGE.into()),
            (true, false) => Ok(Some(parsed)),
        }
    }

    fn take(&mut self, name: &str, value: &str) -> Option<()> {
        match name {
            "--screenshot" => self.screenshot = value.into(),
            "--at" => {
                let parts: Option<Vec<u64>> =
                    value.split(':').map(|part| part.parse().ok()).collect();
                let [day, hour, minute] = <[u64; 3]>::try_from(parts?).ok()?;
                self.at = Some(day * DAY + hour * HOUR + minute * MINUTE);
            }
            "--until" => self.until = Some(value.into()),
            "--size" => {
                let (w, h) = value.split_once('x')?;
                self.size = Some((w.parse().ok()?, h.parse().ok()?));
            }
            "--look" => self.look = Some(pair(value)?),
            "--distance" => self.distance = value.parse().ok()?,
            "--turn" => self.turn = value.parse::<f32>().ok()?.to_radians(),
            "--pitch" => self.pitch = value.parse::<f32>().ok()?.to_radians(),
            "--select" => self.select = Some(value.into()),
            "--tell" => self.tell.push(value.into()),
            "--walls" => {
                self.walls = Some(match value {
                    "cut" => Walls::Cut,
                    "up" => Walls::Up,
                    "down" => Walls::Down,
                    _ => return None,
                });
            }
            "--file" => self.files.push(value.into()),
            "--hang" => self.hang = Some(pair(value)?),
            "--wall" => {
                let (from, to) = value.split_once(':')?;
                self.wall = Some((pair(from)?, pair(to)?));
            }
            "--hold" => {
                let (kind, at) = value.split_once(':')?;
                self.hold = Some((kind.into(), pair(at)?));
            }
            "--click" => self.click = Some(Vec3::from(<[f32; 3]>::try_from(list(value)?).ok()?)),
            "--after" => self.after = value.parse().ok()?,
            "--open" => self.open.push(value.into()),
            _ => return None,
        }
        Some(())
    }
}

pub fn run(args: &Args) -> Result<(), String> {
    let (width, height) = args.size.unwrap_or((1280, 720));
    let mut gpu = Gpu::offscreen(width, height)?;
    let mut game = Game::new(&mut gpu, None, false);
    game.set_frame(Vec2::new(width as f32, height as f32), 1.0);
    match crate::release::read(gpu.encoding()) {
        Ok(release) => game.stock(&mut gpu, release),
        Err(why) => crate::log(&format!("{why}; plain models instead")),
    }
    for path in &args.files {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        game.receive(
            &path.file_name().unwrap_or_default().to_string_lossy(),
            &bytes,
        );
    }
    let on_floor = |at: Vec2| Vec3::new(at.x, 0.0, at.y);
    let middle = {
        let lot = game
            .sim()
            .state
            .lots
            .values()
            .next()
            .map_or((16, 13), |lot| lot.size);
        Vec2::new(f32::from(lot.0), f32::from(lot.1)) / 2.0
    };
    let look = args.look.unwrap_or(middle + Vec2::new(0.0, -0.6));
    if let Some(at) = args.hang {
        // Seen from straight before the wall, with all walls up, whatever the picture shows later.
        game.set_walls(Walls::Up);
        game.pose(at, 6.0, 0.0, 0.5);
        game.show(&mut gpu, 0.0);
        let at = game
            .pixel(Vec3::new(at.x, 1.5, at.y))
            .ok_or("--hang is out of sight")?;
        game.press(at);
        game.release(at);
        game.pressed(Press::Build);
    } else if !args.files.is_empty() {
        game.back();
        game.back();
    }
    // The time in between passes without pictures.
    let start = game.sim().state.step;
    let to = args.at.unwrap_or(start).max(start);
    while game.sim().state.step < to {
        game.sim().step();
    }
    if let Some(words) = &args.until {
        for _ in 0..3 * DAY {
            let sim = game.sim();
            if sim
                .state
                .people
                .values()
                .any(|p| crate::words::doing(sim, p).contains(words.as_str()))
            {
                break;
            }
            sim.step();
        }
        // Let them settle into it.
        (0..2 * MINUTE).for_each(|_| game.sim().step());
    }
    game.sim().take_events();
    if let Some(name) = &args.select {
        game.select_named(name);
    }
    for words in &args.tell {
        game.tell_in_words(words)?;
    }
    if !args.tell.is_empty() {
        (0..(3 + args.after) * MINUTE).for_each(|_| game.sim().step());
    }
    game.set_walls(args.walls.unwrap_or(Walls::Cut));
    game.pose(look, args.distance, args.turn, args.pitch);
    // A second of the game, so that everybody is in the middle of what they do.
    for _ in 0..30 {
        game.play(0.034);
        game.show(&mut gpu, 0.034);
    }
    gpu.warm_up();
    let pixel = |game: &Game, at: Vec3| game.pixel(at).ok_or("a point is out of sight".to_owned());
    if let Some((from, to)) = args.wall {
        game.pressed(Press::Build);
        game.pressed(Press::Shelf(Shelf::Walls));
        game.pressed(Press::Tool(Tool::Wall));
        let (from, to) = (pixel(&game, on_floor(from))?, pixel(&game, on_floor(to))?);
        game.press(from);
        game.point(Some(to));
    }
    if let Some((kind, at)) = &args.hold {
        game.pressed(Press::Build);
        let group = game
            .sim()
            .catalogue()
            .kind_of(&kind.as_str().into())
            .map(|kind| kind.group.clone());
        let group = crate::hud::groups(game.sim())
            .iter()
            .position(|g| Some(g) == group.as_ref());
        game.pressed(Press::Shelf(group.map_or(Shelf::Walls, Shelf::Group)));
        game.pressed(Press::Tool(Tool::Piece(kind.as_str().into())));
        let at = pixel(&game, on_floor(*at))?;
        game.point(Some(at));
    }
    if let Some(at) = args.click {
        let at = pixel(&game, at)?;
        game.press(at);
    }
    for panel in &args.open {
        match panel.as_str() {
            "help" => game.pressed(Press::Help),
            "tutorial" => game.teach(true),
            "lesson" => game.next_lesson(),
            "files" => game.pressed(Press::Files),
            "purse" => game.pressed(Press::Purse),
            "street" => game.pressed(Press::Street),
            "life" => game.pressed(Press::Life(true)),
            "work" => {
                let id = game.selected().ok_or("--open work needs --select")?;
                game.pressed(Press::Work(id));
            }
            "circles" => {
                let id = game.selected().ok_or("--open circles needs --select")?;
                game.pressed(Press::Circles(id));
            }
            _ => return Err(USAGE.into()),
        }
    }
    game.set_bare(args.bare);
    game.draw(&mut gpu, 0.0)?;
    write(&gpu, &args.screenshot)?;
    if args.write {
        game.pressed(Press::KeepHome);
        for ask in game.take_asks() {
            if let Ask::Write { name, text } = ask {
                let path = args.screenshot.with_file_name(name);
                std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
    }
    println!("{}", game.state(gpu.renderer()));
    Ok(())
}

fn write(gpu: &Gpu, path: &Path) -> Result<(), String> {
    let (width, height, pixels) = gpu.read_frame()?;
    let whole =
        image::RgbaImage::from_raw(width, height, pixels).ok_or("the frame is not whole")?;
    let flat = image::DynamicImage::ImageRgba8(whole).to_rgb8();
    flat.save(path)
        .map_err(|error| format!("{}: {error}", path.display()))
}
