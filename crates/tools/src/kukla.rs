//! Перевод описания куклы из формата нарезки в формат игры.
//!
//! Формат нарезки: `poryadok` (порядок рисования, запись `golova_*` означает все лица,
//! запись со скобками означает предмет, который виден не всегда), `chasti` (части с
//! файлом, местом, осью вращения, родителем и гнездом) и кадры анимаций, где гнёзда
//! лежат прямо в кадре рядом с `face`, `env` и `props`.

use kit::puppet::{AnimData, FrameData, PartData, PuppetData, SlotPose};
use serde_json::Value;
use std::collections::BTreeMap;

/// Что получилось после уменьшения одной картинки.
pub struct Shrunk {
    pub file: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    /// Рамка непрозрачных точек внутри картинки.
    pub bbox: Option<(u32, u32, u32, u32)>,
}

const FACE_PREFIX: &str = "golova_";
/// Лицо спокойной позы: по нему считается рамка фигуры.
const REST_FACE: &str = "spokoynoe";
/// Имя предмета, который кадры включают признаком `env`.
const ENVELOPE: &str = "konvert";

fn num(v: &Value, what: &str) -> Result<f64, String> {
    v.as_f64().ok_or_else(|| format!("{what}: нужно число"))
}

fn round3(v: f64) -> f32 {
    ((v * 1000.0).round() / 1000.0) as f32
}

/// Переводит куклу. `shrink_part` получает имя файла части и её место на большом
/// холсте, уменьшает картинку и сообщает, что получилось.
pub fn convert(
    rig: &Value,
    anims: &Value,
    k: u32,
    mut shrink_part: impl FnMut(&str, u32, u32) -> Result<Shrunk, String>,
) -> Result<PuppetData, String> {
    let kf = k as f64;
    let chasti = rig["chasti"].as_object().ok_or("нет раздела chasti")?;
    let order = rig["poryadok"].as_array().ok_or("нет раздела poryadok")?;
    let holst = rig["holst"].as_array().ok_or("нет раздела holst")?;

    // Порядок рисования по именам частей с пометкой, предмет ли это.
    let mut names: Vec<(String, bool)> = Vec::new();
    for entry in order {
        let entry = entry.as_str().ok_or("poryadok: нужна строка")?;
        if let Some(prefix) = entry.strip_suffix('*') {
            let before = names.len();
            names.extend(
                chasti
                    .keys()
                    .filter(|n| n.starts_with(prefix))
                    .map(|n| (n.clone(), false)),
            );
            if names.len() == before {
                return Err(format!("poryadok: нет частей {entry}"));
            }
        } else if let Some((name, _)) = entry.split_once(" (") {
            names.push((name.to_string(), true));
        } else {
            names.push((entry.to_string(), false));
        }
    }
    // Части вне порядка рисования (огонёк дракончика) это предметы поверх всего.
    for name in chasti.keys() {
        if !names.iter().any(|(n, _)| n == name) {
            names.push((name.clone(), true));
        }
    }

    let mut parts = Vec::with_capacity(names.len());
    let mut bounds: Option<(f32, f32, f32, f32)> = None;
    for (name, is_prop) in &names {
        let c = chasti
            .get(name)
            .ok_or_else(|| format!("poryadok: нет части {name}"))?;
        let file = c["fayl"]
            .as_str()
            .ok_or_else(|| format!("{name}: нет файла"))?;
        let x = num(&c["x"], name)? as u32;
        let y = num(&c["y"], name)? as u32;
        let s = shrink_part(file, x, y)?;
        let pivot = c["os_vrashcheniya"]
            .as_array()
            .ok_or_else(|| format!("{name}: нет оси вращения"))?;
        let parent = match c["roditel"].as_str() {
            Some(p) => Some(
                names
                    .iter()
                    .position(|(n, _)| n == p)
                    .ok_or_else(|| format!("{name}: нет родителя {p}"))?,
            ),
            None => None,
        };
        let face = name.strip_prefix(FACE_PREFIX).map(str::to_string);
        // Рамка фигуры: тело и спокойное лицо, без предметов.
        let counts = !is_prop && face.as_deref().is_none_or(|f| f == REST_FACE);
        if let (true, Some((bx, by, bw, bh))) = (counts, s.bbox) {
            let (l, t) = (s.x as f32 + bx as f32, s.y as f32 + by as f32);
            let (r, b) = (l + bw as f32, t + bh as f32);
            bounds = Some(match bounds {
                None => (l, t, r, b),
                Some((l0, t0, r0, b0)) => (l0.min(l), t0.min(t), r0.max(r), b0.max(b)),
            });
        }
        parts.push(PartData {
            name: name.clone(),
            file: s.file,
            x: s.x as f32,
            y: s.y as f32,
            w: s.w as f32,
            h: s.h as f32,
            pivot: [
                round3(num(&pivot[0], name)? / kf),
                round3(num(&pivot[1], name)? / kf),
            ],
            parent,
            slot: c["slot"].as_str().unwrap_or(name).to_string(),
            face,
            prop: is_prop.then(|| name.clone()),
        });
    }
    let (l, t, r, b) = bounds.ok_or("у куклы нет видимых частей")?;

    let mut animations = BTreeMap::new();
    let list = anims["animations"]
        .as_object()
        .ok_or("нет раздела animations")?;
    for (name, a) in list {
        let frames = a["frames"]
            .as_array()
            .ok_or_else(|| format!("{name}: нет кадров"))?;
        let mut out = Vec::with_capacity(frames.len());
        for f in frames {
            let f = f
                .as_object()
                .ok_or_else(|| format!("{name}: кадр не объект"))?;
            let mut frame = FrameData {
                face: REST_FACE.to_string(),
                props: Vec::new(),
                pose: BTreeMap::new(),
            };
            for (key, v) in f {
                match key.as_str() {
                    "face" => {
                        frame.face = v
                            .as_str()
                            .ok_or_else(|| format!("{name}: face не строка"))?
                            .to_string()
                    }
                    "env" => {
                        if v.as_bool() == Some(true) {
                            frame.props.push(ENVELOPE.to_string());
                        }
                    }
                    "props" => {
                        for p in v
                            .as_array()
                            .ok_or_else(|| format!("{name}: props не список"))?
                        {
                            frame.props.push(
                                p.as_str()
                                    .ok_or_else(|| format!("{name}: props не строки"))?
                                    .to_string(),
                            );
                        }
                    }
                    slot => {
                        let o = v
                            .as_object()
                            .ok_or_else(|| format!("{name}: неизвестное поле кадра {slot}"))?;
                        let mut p = SlotPose::default();
                        for (pk, pv) in o {
                            let n = num(pv, slot)?;
                            match pk.as_str() {
                                "dx" => p.dx = round3(n / kf),
                                "dy" => p.dy = round3(n / kf),
                                "rot" => p.rot = round3(n),
                                "sx" => p.sx = round3(n),
                                "sy" => p.sy = round3(n),
                                other => {
                                    return Err(format!("{name}: неизвестное поле позы {other}"))
                                }
                            }
                        }
                        frame.pose.insert(slot.to_string(), p);
                    }
                }
            }
            out.push(frame);
        }
        animations.insert(
            name.clone(),
            AnimData {
                looped: a["loop"].as_bool().unwrap_or(true),
                frames: out,
            },
        );
    }

    Ok(PuppetData {
        canvas: [
            round3(num(&holst[0], "holst")? / kf),
            round3(num(&holst[1], "holst")? / kf),
        ],
        anchor: [(l + r) / 2.0, b],
        bounds: [l, t, r - l, b - t],
        fps: num(&anims["fps"], "fps")? as f32,
        parts,
        animations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rig() -> Value {
        json!({
            "holst": [2048, 2048],
            "poryadok": ["tail", "torso", "konvert (tolko s pismom)", "golova_*"],
            "chasti": {
                "torso": {"fayl": "g-torso.png", "x": 400, "y": 800, "os_vrashcheniya": [1000, 1600], "roditel": null, "slot": "torso"},
                "tail": {"fayl": "g-tail.png", "x": 200, "y": 1200, "os_vrashcheniya": [700, 1600], "roditel": "torso", "slot": "tail"},
                "konvert": {"fayl": "g-konvert.png", "x": 0, "y": 0, "os_vrashcheniya": [40, 40], "roditel": "torso", "slot": "konvert"},
                "golova_spokoynoe": {"fayl": "g-golova_spokoynoe.png", "x": 800, "y": 160, "os_vrashcheniya": [1000, 800], "roditel": "torso", "slot": "head"},
                "golova_govorit": {"fayl": "g-golova_govorit.png", "x": 800, "y": 160, "os_vrashcheniya": [1000, 800], "roditel": "torso", "slot": "head"},
                "ogonyok": {"fayl": "g-ogonyok.png", "x": 1200, "y": 400, "os_vrashcheniya": [1200, 500], "roditel": "golova_spokoynoe", "slot": "ogonyok"}
            }
        })
    }
    fn anims() -> Value {
        json!({"fps": 12, "animations": {
            "a": {"loop": true, "frames": [
                {"face": "govorit", "env": true, "torso": {"dy": -70.0, "sy": 1.02}, "head": {"rot": 3.4641016}},
                {"face": "spokoynoe", "props": ["ogonyok"], "tail": {"dx": 8, "rot": -0.25}}
            ]},
            "b": {"loop": false, "frames": [{"face": "spokoynoe"}]}
        }})
    }
    fn fake(file: &str, x: u32, y: u32) -> Result<Shrunk, String> {
        Ok(Shrunk {
            file: file.to_string(),
            x: (x / 4) as i32,
            y: (y / 4) as i32,
            w: 100,
            h: 200,
            bbox: Some((0, 0, 100, 200)),
        })
    }

    #[test]
    fn order_faces_props_and_parents_are_resolved() {
        let d = convert(&rig(), &anims(), 4, fake).unwrap();
        let names: Vec<&str> = d.parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "tail",
                "torso",
                "konvert",
                "golova_govorit",
                "golova_spokoynoe",
                "ogonyok"
            ]
        );
        assert_eq!(d.parts[0].parent, Some(1));
        assert_eq!(d.parts[2].prop.as_deref(), Some("konvert"));
        assert_eq!(d.parts[3].face.as_deref(), Some("govorit"));
        assert_eq!(d.parts[3].slot, "head");
        assert_eq!(d.parts[5].prop.as_deref(), Some("ogonyok"));
        assert_eq!(
            d.parts[5].parent,
            Some(4),
            "огонёк держится за спокойную голову"
        );
        assert_eq!(d.parts[1].pivot, [250.0, 400.0]);
        assert_eq!(d.canvas, [512.0, 512.0]);
        assert!(kit::puppet::Puppet::new(d).is_ok());
    }

    #[test]
    fn frames_are_scaled_and_flags_become_props() {
        let d = convert(&rig(), &anims(), 4, fake).unwrap();
        let a = &d.animations["a"];
        assert!(a.looped && !d.animations["b"].looped);
        assert_eq!(a.frames[0].face, "govorit");
        assert_eq!(a.frames[0].props, ["konvert"]);
        assert_eq!(
            a.frames[0].pose["torso"],
            SlotPose {
                dy: -17.5,
                sy: 1.02,
                ..SlotPose::default()
            }
        );
        assert_eq!(a.frames[0].pose["head"].rot, 3.464);
        assert_eq!(a.frames[1].props, ["ogonyok"]);
        assert_eq!(
            a.frames[1].pose["tail"],
            SlotPose {
                dx: 2.0,
                rot: -0.25,
                ..SlotPose::default()
            }
        );
    }

    #[test]
    fn bounds_cover_body_and_rest_face_only() {
        let d = convert(&rig(), &anims(), 4, fake).unwrap();
        // Хвост (50,300), туловище (100,200), спокойная голова (200,40), все 100×200.
        // Конверт в (0,0) и огонёк не считаются.
        assert_eq!(d.bounds, [50.0, 40.0, 250.0, 460.0]);
        assert_eq!(d.anchor, [175.0, 500.0]);
    }

    #[test]
    fn broken_descriptions_are_reported() {
        let mut r = rig();
        r["chasti"]["tail"]["roditel"] = json!("net");
        assert!(convert(&r, &anims(), 4, fake).is_err());
        let mut r = rig();
        r["poryadok"] = json!(["torso", "krylo"]);
        assert!(convert(&r, &anims(), 4, fake).is_err());
        let mut a = anims();
        a["animations"]["a"]["frames"][0]["head"] = json!({"povorot": 1});
        assert!(convert(&rig(), &a, 4, fake).is_err());
        let mut a = anims();
        a["animations"]["a"]["frames"][0]["strannoe"] = json!(5);
        assert!(convert(&rig(), &a, 4, fake).is_err());
    }
}
