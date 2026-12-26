//! «Городок с почтой»: пробная сборка с одной технической сценой.
//!
//! Задача пробной сборки: убедиться, что на Windows и Android работают окно и
//! масштаб, касание, картинки, кукольная анимация, звук и сохранение.

// В готовой сборке для Windows не открывается чёрное окно консоли.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod save;
mod scene;

use kit::clock::StepClock;
use kit::gesture::{Gestures, Outcome, RawInput};
use kit::gfx::{colors, Painter, PuppetSprite};
use kit::input::Input;
use kit::puppet::Placement;
use kit::sound::Sounds;
use kit::{assets, wav};
use macroquad::color::Color;
use macroquad::texture::Texture2D;
use macroquad::window::{clear_background, next_frame, Conf};
use scene::{Effect, Scene, CART_WIDTH, HEROES, HERO_HEIGHT, SPOTS};

/// Цвет до загрузки картинок и под фоном.
const BACKDROP: Color = Color::new(0.47, 0.66, 0.33, 1.0);
/// Не чаще одного сохранения за столько шагов, пока тележка едет.
const SAVE_EVERY_STEPS: u64 = 120;

fn conf() -> Conf {
    Conf {
        window_title: "Городок с почтой (проба)".to_string(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        window_resizable: true,
        fullscreen: cfg!(target_os = "android"),
        // Сглаживание не нужно: рисуем готовые картинки. Значение 1 по умолчанию на Android
        // означает «не меньше одной выборки», и в эмуляторе такого режима экрана нет.
        sample_count: 0,
        ..Default::default()
    }
}

struct Pictures {
    background: Texture2D,
    cart: Texture2D,
    heroes: Vec<PuppetSprite>,
}

async fn load_pictures() -> Result<Pictures, String> {
    let manifest = assets::load_manifest().await?;
    let image = |code: &str| {
        manifest
            .images
            .get(code)
            .cloned()
            .ok_or(format!("manifest: net kartinki {code}"))
    };
    let background = assets::load_texture(&image("fon-ploshchad")?).await?;
    let cart = assets::load_texture(&image("telezhka")?).await?;
    let mut heroes = Vec::with_capacity(HEROES.len());
    for code in HEROES {
        let path = manifest
            .puppets
            .get(code)
            .ok_or(format!("manifest: net geroya {code}"))?;
        let sprite = PuppetSprite::load(path).await?;
        for anim in [scene::ANIM_IDLE, scene::ANIM_HAPPY] {
            if !sprite.puppet.has_animation(anim) {
                return Err(format!("{code}: net animacii {anim}"));
            }
        }
        heroes.push(sprite);
    }
    Ok(Pictures {
        background,
        cart,
        heroes,
    })
}

async fn load_sounds() -> Sounds {
    // У каждого героя свой колокольчик: три ноты пентатоники от своей ступени.
    const SCALE: [f32; 9] = [
        392.0, 440.0, 523.25, 587.33, 659.25, 783.99, 880.0, 1046.5, 1174.66,
    ];
    let mut sounds = Sounds::new();
    sounds.add_generated("kasanie", &wav::tap()).await;
    sounds.add_generated("fon", &wav::ambience()).await;
    sounds.add_generated("kolesa", &wav::wheels()).await;
    for i in 0..HEROES.len() {
        sounds
            .add_generated(
                &format!("geroy-{i}"),
                &wav::chime(&[SCALE[i], SCALE[i + 1], SCALE[i + 2]]),
            )
            .await;
    }
    sounds
}

/// Показывает причину сбоя загрузки вместо падения программы.
async fn show_failure(message: String) -> ! {
    macroquad::logging::error!("zagruzka: {message}");
    let mut painter = Painter::new();
    loop {
        clear_background(Color::new(0.35, 0.1, 0.1, 1.0));
        painter.begin();
        painter.debug_text("Zagruzka ne udalas:", 280.0, 300.0, 48.0, colors::WHITE);
        for (i, line) in message.as_bytes().chunks(70).enumerate() {
            painter.debug_text(
                &String::from_utf8_lossy(line),
                280.0,
                370.0 + 50.0 * i as f32,
                36.0,
                colors::WHITE,
            );
        }
        next_frame().await;
    }
}

#[macroquad::main(conf)]
async fn main() {
    // Первый кадр до загрузки, чтобы окно не стояло белым.
    clear_background(BACKDROP);
    next_frame().await;

    let pictures = match load_pictures().await {
        Ok(p) => p,
        Err(e) => show_failure(e).await,
    };
    let mut sounds = load_sounds().await;

    let save_dir = save::save_dir();
    let (saved, loaded) = save::load(&save_dir);
    let mut scene = Scene::new(&saved);
    // Если сохранение есть, но не читается, игра в него не пишет.
    let may_write = loaded != save::Loaded::Unreadable;
    let mut save_failed = false;
    let mut last_save_step = 0u64;

    let mut input = Input::new();
    let mut gestures = Gestures::new();
    gestures.set_point_target(Some(scene::BACKGROUND));
    let mut clock = StepClock::new();
    let mut painter = Painter::new();
    let mut effects: Vec<Effect> = Vec::new();
    let mut paused = false;
    let mut fingers_down = 0i32;
    // Свои монотонные часы: системные могут быть переведены.
    let mut last_frame = std::time::Instant::now();

    // Закрытие окна сначала сохраняет игру.
    macroquad::input::prevent_quit();
    sounds.start_loop("fon", 0.5);

    loop {
        let now = std::time::Instant::now();
        let frame_seconds = now.duration_since(last_frame).as_secs_f64();
        last_frame = now;

        // Смена размера экрана отменяет жест: цель могла уехать из-под пальца.
        if painter.begin() {
            let o = gestures.cancel();
            scene.on_gesture(o, (0.0, 0.0), &mut effects);
        }
        let view = *painter.view();
        let mut resumed = false;

        for raw in input.poll() {
            match raw {
                // Пауза: приложение свернули или окно потеряло фокус. Событие может
                // прийти дважды, поэтому обработка безопасна при повторе.
                RawInput::Paused => {
                    if !paused {
                        paused = true;
                        sounds.stop_all_loops();
                        if may_write && scene.dirty {
                            save_failed = save::store(&save_dir, &scene.snapshot()).is_err();
                            scene.dirty = save_failed;
                        }
                    }
                    fingers_down = 0;
                }
                RawInput::Resumed => {
                    if paused {
                        paused = false;
                        resumed = true;
                        sounds.start_loop("fon", 0.5);
                        if scene.cart_goal.is_some() {
                            sounds.start_loop("kolesa", 0.6);
                        }
                    }
                    continue;
                }
                // На паузе касания в сцену не подаются.
                _ if paused => continue,
                RawInput::Down { .. } => fingers_down += 1,
                RawInput::Up { .. } | RawInput::Cancel { .. } => {
                    fingers_down = (fingers_down - 1).max(0)
                }
            }
            let point = match raw {
                RawInput::Up { x, y, .. } => view.to_canvas(x, y),
                _ => (0.0, 0.0),
            };
            let outcome: Outcome = gestures.feed(raw, &view, scene.targets(), clock.next_step());
            scene.on_gesture(outcome, point, &mut effects);
        }

        if resumed {
            // Время паузы в игру не идёт: отсчёт начинается заново.
            clock.resume();
        } else if !paused {
            for _ in 0..clock.advance(frame_seconds) {
                scene.step(&mut effects);
            }
        }

        for e in effects.drain(..) {
            match e {
                Effect::TapSound => sounds.play("kasanie", 0.8),
                Effect::HeroSound(i) => sounds.play(&format!("geroy-{i}"), 0.9),
                Effect::CartStarted => sounds.start_loop("kolesa", 0.6),
                Effect::CartStopped => sounds.stop_loop("kolesa"),
            }
        }

        // Сохранение: сразу, когда тележка стоит, и не чаще раза в две секунды в пути.
        // Неудачная запись повторяется через две секунды.
        let step = clock.next_step();
        let quitting = macroquad::input::is_quit_requested();
        let due = if save_failed || scene.cart_goal.is_some() {
            step >= last_save_step + SAVE_EVERY_STEPS
        } else {
            true
        };
        if may_write && scene.dirty && (due || quitting) {
            save_failed = save::store(&save_dir, &scene.snapshot()).is_err();
            scene.dirty = save_failed;
            last_save_step = step;
        }
        if quitting {
            break;
        }

        draw(&mut painter, &pictures, &scene);
        let fps = macroquad::time::get_fps();
        let line1 = format!(
            "FPS {fps}  screen {:.0}x{:.0}  scale {:.3}  fingers {fingers_down}  step {step}",
            view.screen_w, view.screen_h, view.scale
        );
        let line2 = format!(
            "taps {}  save: {}{}  v{}",
            scene.taps,
            match loaded {
                save::Loaded::Fresh => "new",
                save::Loaded::Restored => "restored",
                save::Loaded::Damaged => "damaged file set aside",
                save::Loaded::Newer => "newer version file set aside",
                save::Loaded::Unreadable => "FILE UNREADABLE, not writing",
            },
            match (save_failed, paused) {
                (true, _) => "  WRITE FAILED",
                (false, true) => "  PAUSED",
                _ => "",
            },
            env!("CARGO_PKG_VERSION")
        );
        painter.rect(250.0, 10.0, 1000.0, 84.0, Color::new(0.0, 0.0, 0.0, 0.45));
        painter.debug_text(&line1, 264.0, 44.0, 32.0, colors::WHITE);
        painter.debug_text(&line2, 264.0, 80.0, 32.0, colors::WHITE);
        painter.bars();

        next_frame().await;
    }
}

fn draw(painter: &mut Painter, pictures: &Pictures, scene: &Scene) {
    clear_background(BACKDROP);
    painter.image(
        &pictures.background,
        0.0,
        0.0,
        contract::CANVAS_W as f32,
        contract::CANVAS_H as f32,
        colors::WHITE,
    );

    // Что ниже на экране, то ближе: рисуется позже.
    let mut order: Vec<(f32, Option<usize>)> =
        (0..HEROES.len()).map(|i| (SPOTS[i].1, Some(i))).collect();
    order.push((scene.cart.1, None));
    order.sort_by(|a, b| a.0.total_cmp(&b.0));

    for (_, who) in order {
        match who {
            Some(i) => {
                let sprite = &pictures.heroes[i];
                let (anim, time) = scene.hero_anim(i);
                // Нажатый герой чуть крупнее: видно, что касание принято.
                let grow = if scene.hero_pressed(i) { 1.06 } else { 1.0 };
                let scale = HERO_HEIGHT / sprite.puppet.data().bounds[3] * grow;
                let place = Placement {
                    x: SPOTS[i].0,
                    y: SPOTS[i].1,
                    scale,
                    flip: false,
                };
                painter.puppet(sprite, anim, time, &place, colors::WHITE);
            }
            None => {
                let (w, h) = (pictures.cart.width(), pictures.cart.height());
                let height = CART_WIDTH * h / w;
                let (x, y) = (scene.cart.0 - CART_WIDTH / 2.0, scene.cart.1 - height);
                painter.image_flipped(
                    &pictures.cart,
                    x,
                    y,
                    CART_WIDTH,
                    height,
                    scene.cart_flip,
                    colors::WHITE,
                );
            }
        }
    }
}

#[cfg(test)]
mod asset_tests {
    //! Проверка, что файлы игры в репозитории целы и согласованы с кодом.
    use kit::assets::Manifest;
    use kit::puppet::{Puppet, PuppetData};
    use std::path::PathBuf;

    fn assets() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    #[test]
    fn every_file_named_in_manifest_exists_and_every_hero_is_valid() {
        let root = assets();
        let manifest: Manifest =
            serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
        for code in ["fon-ploshchad", "telezhka"] {
            assert!(
                root.join(&manifest.images[code]).is_file(),
                "нет картинки {code}"
            );
        }
        for code in super::HEROES {
            let rel = &manifest.puppets[code];
            let data: PuppetData =
                serde_json::from_slice(&std::fs::read(root.join(rel)).unwrap()).unwrap();
            let dir = root.join(kit::assets::parent_dir(rel));
            for part in &data.parts {
                assert!(
                    dir.join(&part.file).is_file(),
                    "{code}: нет файла {}",
                    part.file
                );
            }
            let puppet = Puppet::new(data).unwrap_or_else(|e| panic!("{code}: {e}"));
            for anim in [super::scene::ANIM_IDLE, super::scene::ANIM_HAPPY] {
                assert!(puppet.has_animation(anim), "{code}: нет анимации {anim}");
            }
        }
    }

    #[test]
    fn android_package_name_matches_save_folder_and_program_name() {
        let manifest =
            std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
                .unwrap();
        let line = format!("package_name = \"{}\"", crate::save::ANDROID_PACKAGE);
        assert!(
            manifest.contains(&line),
            "имя пакета в Cargo.toml и в save.rs разное"
        );
        // Упаковщик грузит библиотеку по последней части имени пакета.
        assert_eq!(
            crate::save::ANDROID_PACKAGE.rsplit('.').next(),
            Some(env!("CARGO_PKG_NAME"))
        );
    }
}
