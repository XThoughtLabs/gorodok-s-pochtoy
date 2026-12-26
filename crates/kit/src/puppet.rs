//! Кукла героя: части с точкой вращения и родителем, позы по кадрам.
//!
//! Формат и математика те же, что у инструмента нарезки: матрица части равна
//! `T(ось + сдвиг) · R · S · T(−ось)`, матрица родителя умножается слева,
//! положительный угол поворачивает против часовой стрелки на экране (ось y вниз).
//! Здесь только расчёт: модуль не зависит от движка и проверяется тестами.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Описание куклы в файле `kukla.json` (его пишет инструмент подготовки).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PuppetData {
    /// Размер холста куклы в её собственных точках.
    pub canvas: [f32; 2],
    /// Точка опоры: середина низа фигуры в спокойной позе.
    pub anchor: [f32; 2],
    /// Рамка фигуры в спокойной позе: x, y, ширина, высота.
    pub bounds: [f32; 4],
    /// Кадров анимации в секунду.
    pub fps: f32,
    /// Части в порядке рисования, от дальней к ближней.
    pub parts: Vec<PartData>,
    pub animations: BTreeMap<String, AnimData>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PartData {
    pub name: String,
    /// Имя файла картинки рядом с `kukla.json`.
    pub file: String,
    /// Левый верхний угол картинки на холсте куклы.
    pub x: f32,
    pub y: f32,
    /// Размер картинки.
    pub w: f32,
    pub h: f32,
    /// Точка вращения на холсте куклы.
    pub pivot: [f32; 2],
    /// Номер родительской части в списке `parts`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    /// Имя гнезда позы. Все лица делят гнездо `head`.
    pub slot: String,
    /// Часть рисуется только при этом лице.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    /// Часть рисуется только когда кадр называет этот предмет.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AnimData {
    #[serde(rename = "loop")]
    pub looped: bool,
    pub frames: Vec<FrameData>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FrameData {
    pub face: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<String>,
    #[serde(default)]
    pub pose: BTreeMap<String, SlotPose>,
}

fn one() -> f32 {
    1.0
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// Поза одного гнезда: сдвиг, угол в градусах, растяжение.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct SlotPose {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dx: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dy: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rot: f32,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub sx: f32,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub sy: f32,
}

impl Default for SlotPose {
    fn default() -> Self {
        SlotPose {
            dx: 0.0,
            dy: 0.0,
            rot: 0.0,
            sx: 1.0,
            sy: 1.0,
        }
    }
}

impl SlotPose {
    fn lerp(a: SlotPose, b: SlotPose, t: f32) -> SlotPose {
        let l = |x: f32, y: f32| x + (y - x) * t;
        SlotPose {
            dx: l(a.dx, b.dx),
            dy: l(a.dy, b.dy),
            rot: l(a.rot, b.rot),
            sx: l(a.sx, b.sx),
            sy: l(a.sy, b.sy),
        }
    }
}

/// Аффинное преобразование: `x' = a·x + b·y + tx`, `y' = c·x + d·y + ty`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn translate(tx: f32, ty: f32) -> Affine {
        Affine {
            tx,
            ty,
            ..Affine::IDENTITY
        }
    }

    pub fn scale(sx: f32, sy: f32) -> Affine {
        Affine {
            a: sx,
            d: sy,
            ..Affine::IDENTITY
        }
    }

    /// Поворот на экране по часовой стрелке, угол в радианах.
    pub fn rotate(angle: f32) -> Affine {
        let (s, c) = angle.sin_cos();
        Affine {
            a: c,
            b: -s,
            c: s,
            d: c,
            ..Affine::IDENTITY
        }
    }

    /// Произведение `self · rhs`: сначала действует `rhs`, потом `self`.
    pub fn then_after(self, rhs: Affine) -> Affine {
        Affine {
            a: self.a * rhs.a + self.b * rhs.c,
            b: self.a * rhs.b + self.b * rhs.d,
            c: self.c * rhs.a + self.d * rhs.c,
            d: self.c * rhs.b + self.d * rhs.d,
            tx: self.a * rhs.tx + self.b * rhs.ty + self.tx,
            ty: self.c * rhs.tx + self.d * rhs.ty + self.ty,
        }
    }

    pub fn apply(self, x: f32, y: f32) -> [f32; 2] {
        [
            self.a * x + self.b * y + self.tx,
            self.c * x + self.d * y + self.ty,
        ]
    }

    /// Матрица одной части по её позе: `T(ось + сдвиг) · R · S · T(−ось)`.
    pub fn from_pose(pivot: [f32; 2], p: SlotPose) -> Affine {
        let (s, c) = p.rot.to_radians().sin_cos();
        // R · S, где R = [[c, s], [−s, c]].
        let (a, b, cc, d) = (c * p.sx, s * p.sy, -s * p.sx, c * p.sy);
        let [px, py] = pivot;
        Affine {
            a,
            b,
            c: cc,
            d,
            tx: px + p.dx - (a * px + b * py),
            ty: py + p.dy - (cc * px + d * py),
        }
    }
}

/// Куда и как поставить куклу на холсте игры.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Точка холста игры, где стоит точка опоры куклы.
    pub x: f32,
    pub y: f32,
    /// Точек холста игры в одной точке куклы.
    pub scale: f32,
    /// Зеркально по горизонтали.
    pub flip: bool,
}

/// Четырёхугольник одной части на холсте игры: углы картинки по часовой стрелке,
/// начиная с левого верхнего.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// Номер части в списке `parts`.
    pub part: usize,
    pub corners: [[f32; 2]; 4],
}

/// Поза куклы в один миг: лицо, предметы и позы гнёзд. Её можно смешать с другой позой
/// той же куклы и поправить перед рисованием.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose<'a> {
    pub face: &'a str,
    /// Предметы в руках: часть с предметом видна, только если он назван здесь.
    pub props: &'a [String],
    /// Поза по номеру гнезда.
    slots: Vec<SlotPose>,
}

impl<'a> Pose<'a> {
    /// Поза между двумя: доля 0 даёт `from`, доля 1 даёт `to`. Лицо и предметы меняются
    /// на середине. Обе позы должны быть одной куклы.
    pub fn mix(from: &Pose<'a>, to: &Pose<'a>, part: f32) -> Pose<'a> {
        let part = part.clamp(0.0, 1.0);
        let near = if part > 0.5 { to } else { from };
        Pose {
            face: near.face,
            props: near.props,
            slots: from
                .slots
                .iter()
                .zip(&to.slots)
                .map(|(a, b)| SlotPose::lerp(*a, *b, part))
                .collect(),
        }
    }
}

struct Frame {
    face: String,
    props: Vec<String>,
    /// Поза по номеру гнезда.
    pose: Vec<SlotPose>,
}

struct Anim {
    looped: bool,
    frames: Vec<Frame>,
}

/// Проверенная кукла, готовая к расчёту кадров.
pub struct Puppet {
    data: PuppetData,
    /// Имена гнёзд.
    slots: Vec<String>,
    /// Номер гнезда каждой части.
    slot_of: Vec<usize>,
    anims: BTreeMap<String, Anim>,
}

impl Puppet {
    /// Проверяет описание: родители существуют и не образуют круга, у анимаций есть
    /// кадры, лица кадров существуют.
    pub fn new(data: PuppetData) -> Result<Puppet, String> {
        let n = data.parts.len();
        if n == 0 {
            return Err("у куклы нет частей".into());
        }
        if !(data.fps.is_finite() && data.fps > 0.0) {
            return Err("частота кадров должна быть больше нуля".into());
        }
        for (i, p) in data.parts.iter().enumerate() {
            // Цепочка родителей не длиннее числа частей, иначе это круг.
            let mut cur = p.parent;
            let mut hops = 0;
            while let Some(j) = cur {
                if j >= n {
                    return Err(format!("часть {}: нет родителя с номером {j}", p.name));
                }
                hops += 1;
                if hops > n {
                    return Err(format!("часть {}: родители образуют круг", p.name));
                }
                cur = data.parts[j].parent;
            }
            if p.face.is_some() && p.prop.is_some() {
                return Err(format!(
                    "часть {i} ({}) не может быть и лицом, и предметом",
                    p.name
                ));
            }
        }
        let mut slots: Vec<&str> = Vec::new();
        let mut slot_of = Vec::with_capacity(n);
        for p in &data.parts {
            let idx = match slots.iter().position(|s| *s == p.slot) {
                Some(i) => i,
                None => {
                    slots.push(&p.slot);
                    slots.len() - 1
                }
            };
            slot_of.push(idx);
        }
        let mut anims = BTreeMap::new();
        for (name, a) in &data.animations {
            if a.frames.is_empty() {
                return Err(format!("анимация {name}: нет кадров"));
            }
            let mut frames = Vec::with_capacity(a.frames.len());
            for f in &a.frames {
                if !data
                    .parts
                    .iter()
                    .any(|p| p.face.as_deref() == Some(f.face.as_str()))
                {
                    return Err(format!("анимация {name}: нет лица {}", f.face));
                }
                let mut pose = vec![SlotPose::default(); slots.len()];
                // Гнездо без частей (например хвост у героя без хвоста) пропускается.
                for (slot, sp) in &f.pose {
                    if let Some(i) = slots.iter().position(|s| s == slot) {
                        pose[i] = *sp;
                    }
                }
                frames.push(Frame {
                    face: f.face.clone(),
                    props: f.props.clone(),
                    pose,
                });
            }
            anims.insert(
                name.clone(),
                Anim {
                    looped: a.looped,
                    frames,
                },
            );
        }
        let slots = slots.into_iter().map(str::to_string).collect();
        Ok(Puppet {
            data,
            slots,
            slot_of,
            anims,
        })
    }

    pub fn data(&self) -> &PuppetData {
        &self.data
    }

    pub fn has_animation(&self, name: &str) -> bool {
        self.anims.contains_key(name)
    }

    /// Длительность анимации в секундах. Неизвестная анимация даёт ноль.
    pub fn duration(&self, anim: &str) -> f32 {
        self.anims
            .get(anim)
            .map_or(0.0, |a| a.frames.len() as f32 / self.data.fps)
    }

    /// Рамка фигуры на холсте игры при данной постановке: x, y, ширина, высота.
    pub fn placed_bounds(&self, place: &Placement) -> [f32; 4] {
        let [bx, by, bw, bh] = self.data.bounds;
        let [ax, ay] = self.data.anchor;
        let left = if place.flip { ax - (bx + bw) } else { bx - ax };
        [
            place.x + left * place.scale,
            place.y + (by - ay) * place.scale,
            bw * place.scale,
            bh * place.scale,
        ]
    }

    /// Поза анимации на кадре `frame` (кадры считаются с нуля, доля кадра сглаживается).
    /// Зацикленная анимация повторяется в обе стороны, остальные стоят на крайних кадрах.
    pub fn pose(&self, anim: &str, frame: f32) -> Option<Pose<'_>> {
        let a = self.anims.get(anim)?;
        let n = a.frames.len();
        let pos = if frame.is_finite() { frame } else { 0.0 };
        let (i0, i1, t) = if a.looped {
            let p = pos.rem_euclid(n as f32);
            let i = (p.floor() as usize).min(n - 1);
            (i, (i + 1) % n, p - i as f32)
        } else {
            let pos = pos.max(0.0);
            let i = (pos.floor() as usize).min(n - 1);
            (i, (i + 1).min(n - 1), (pos - i as f32).clamp(0.0, 1.0))
        };
        let (f0, f1) = (&a.frames[i0], &a.frames[i1]);
        let slots = f0.pose.iter().zip(&f1.pose);
        Some(Pose {
            face: &f0.face,
            props: &f0.props,
            slots: slots.map(|(a, b)| SlotPose::lerp(*a, *b, t)).collect(),
        })
    }

    /// Поза одного гнезда, чтобы её поправить. У героя без хвоста гнезда `tail` нет.
    pub fn slot_mut<'p>(&self, pose: &'p mut Pose, slot: &str) -> Option<&'p mut SlotPose> {
        let i = self.slots.iter().position(|s| s == slot)?;
        pose.slots.get_mut(i)
    }

    /// Матрица постановки на холст игры: перенос точки опоры в ноль, масштаб, зеркало,
    /// перенос на место.
    pub fn placing(&self, place: &Placement) -> Affine {
        let sx = if place.flip {
            -place.scale
        } else {
            place.scale
        };
        let [ax, ay] = self.data.anchor;
        Affine {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: place.scale,
            tx: place.x - sx * ax,
            ty: place.y - place.scale * ay,
        }
    }

    /// Считает четырёхугольники видимых частей в порядке рисования и дописывает их в
    /// `out`. `time` это секунды от начала анимации; незацикленная анимация
    /// останавливается на последнем кадре. Между кадрами поза сглаживается.
    pub fn quads(&self, anim: &str, time: f32, place: &Placement, out: &mut Vec<Quad>) {
        // До начала анимации стоит её первый кадр.
        let time = if time.is_finite() { time.max(0.0) } else { 0.0 };
        if let Some(pose) = self.pose(anim, time * self.data.fps) {
            self.quads_posed(&pose, &self.placing(place), out);
        }
    }

    /// То же для готовой позы и любой матрицы постановки: она переводит точки холста
    /// куклы в точки холста игры.
    pub fn quads_posed(&self, pose: &Pose, place: &Affine, out: &mut Vec<Quad>) {
        for (i, p) in self.data.parts.iter().enumerate() {
            if p.face.as_ref().is_some_and(|f| f != pose.face) {
                continue;
            }
            if p.prop.as_ref().is_some_and(|x| !pose.props.contains(x)) {
                continue;
            }
            let m = place
                .then_after(self.part_matrix(i, pose))
                .then_after(Affine::translate(p.x, p.y));
            out.push(Quad {
                part: i,
                corners: [
                    m.apply(0.0, 0.0),
                    m.apply(p.w, 0.0),
                    m.apply(p.w, p.h),
                    m.apply(0.0, p.h),
                ],
            });
        }
    }

    /// Где сейчас точка части: `at` это доли ширины и высоты картинки. Так находят
    /// ладонь, чтобы вложить в неё предмет.
    pub fn point_of(
        &self,
        slot: &str,
        at: [f32; 2],
        pose: &Pose,
        place: &Affine,
    ) -> Option<[f32; 2]> {
        let i = self.data.parts.iter().position(|p| p.slot == slot)?;
        let p = &self.data.parts[i];
        let m = place.then_after(self.part_matrix(i, pose));
        Some(m.apply(p.x + p.w * at[0], p.y + p.h * at[1]))
    }

    /// Матрица части на холсте куклы вместе со всеми её родителями.
    fn part_matrix(&self, part: usize, pose: &Pose) -> Affine {
        let parts = &self.data.parts;
        let own = |i: usize| Affine::from_pose(parts[i].pivot, pose.slots[self.slot_of[i]]);
        let mut m = own(part);
        let mut cur = parts[part].parent;
        while let Some(j) = cur {
            m = own(j).then_after(m);
            cur = parts[j].parent;
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str, x: f32, y: f32, pivot: [f32; 2], parent: Option<usize>) -> PartData {
        PartData {
            name: name.into(),
            file: format!("{name}.png"),
            x,
            y,
            w: 20.0,
            h: 10.0,
            pivot,
            parent,
            slot: name.into(),
            face: None,
            prop: None,
        }
    }
    fn frame(pose: &[(&str, SlotPose)]) -> FrameData {
        FrameData {
            face: "f".into(),
            props: vec![],
            pose: pose.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        }
    }
    fn data(frames: Vec<FrameData>, looped: bool) -> PuppetData {
        let mut head = part("head", 100.0, 40.0, [110.0, 50.0], Some(0));
        head.face = Some("f".into());
        let mut other = part("head2", 100.0, 40.0, [110.0, 50.0], Some(0));
        other.slot = "head".into();
        other.face = Some("g".into());
        let mut prop = part("letter", 0.0, 0.0, [0.0, 0.0], None);
        prop.prop = Some("letter".into());
        PuppetData {
            canvas: [200.0, 200.0],
            anchor: [100.0, 200.0],
            bounds: [80.0, 40.0, 60.0, 160.0],
            fps: 10.0,
            parts: vec![
                part("torso", 100.0, 100.0, [100.0, 100.0], None),
                head,
                other,
                prop,
            ],
            animations: [("a".to_string(), AnimData { looped, frames })]
                .into_iter()
                .collect(),
        }
    }
    const HOME: Placement = Placement {
        x: 100.0,
        y: 200.0,
        scale: 1.0,
        flip: false,
    };
    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }
    fn rot(deg: f32) -> SlotPose {
        SlotPose {
            rot: deg,
            ..SlotPose::default()
        }
    }

    #[test]
    fn rest_pose_puts_picture_at_its_place_and_hides_other_faces_and_props() {
        let p = Puppet::new(data(vec![frame(&[])], true)).unwrap();
        let mut q = Vec::new();
        p.quads("a", 0.0, &HOME, &mut q);
        assert_eq!(q.iter().map(|x| x.part).collect::<Vec<_>>(), vec![0, 1]);
        assert!(near(q[0].corners[0], [100.0, 100.0]) && near(q[0].corners[2], [120.0, 110.0]));
    }

    #[test]
    fn positive_angle_turns_counter_clockwise_on_screen() {
        // Точка в 20 точках правее оси при +90° оказывается в 20 точках выше оси.
        let p = Puppet::new(data(vec![frame(&[("torso", rot(90.0))])], true)).unwrap();
        let mut q = Vec::new();
        p.quads("a", 0.0, &HOME, &mut q);
        assert!(near(q[0].corners[0], [100.0, 100.0]));
        assert!(near(q[0].corners[1], [100.0, 80.0]));
    }

    #[test]
    fn child_follows_parent_and_adds_its_own_pose() {
        let shift = SlotPose {
            dx: 5.0,
            dy: -3.0,
            ..SlotPose::default()
        };
        let p = Puppet::new(data(
            vec![frame(&[("torso", shift), ("head", rot(180.0))])],
            true,
        ))
        .unwrap();
        let mut q = Vec::new();
        p.quads("a", 0.0, &HOME, &mut q);
        // Голова: левый верхний угол (100,40) вокруг оси (110,50) на 180° даёт (120,60), плюс сдвиг родителя.
        assert!(near(q[1].corners[0], [125.0, 57.0]));
    }

    #[test]
    fn scale_stretches_about_pivot() {
        let s = SlotPose {
            sx: 2.0,
            sy: 3.0,
            ..SlotPose::default()
        };
        let p = Puppet::new(data(vec![frame(&[("torso", s)])], true)).unwrap();
        let mut q = Vec::new();
        p.quads("a", 0.0, &HOME, &mut q);
        assert!(near(q[0].corners[0], [100.0, 100.0]) && near(q[0].corners[2], [140.0, 130.0]));
    }

    #[test]
    fn placement_moves_scales_and_flips_about_anchor() {
        let p = Puppet::new(data(vec![frame(&[])], true)).unwrap();
        let mut q = Vec::new();
        p.quads(
            "a",
            0.0,
            &Placement {
                x: 500.0,
                y: 900.0,
                scale: 2.0,
                flip: false,
            },
            &mut q,
        );
        assert!(near(q[0].corners[0], [500.0, 700.0]) && near(q[0].corners[2], [540.0, 720.0]));
        q.clear();
        p.quads(
            "a",
            0.0,
            &Placement {
                x: 500.0,
                y: 900.0,
                scale: 2.0,
                flip: true,
            },
            &mut q,
        );
        assert!(near(q[0].corners[0], [500.0, 700.0]) && near(q[0].corners[2], [460.0, 720.0]));
    }

    #[test]
    fn placed_bounds_follow_placement() {
        let p = Puppet::new(data(vec![frame(&[])], true)).unwrap();
        assert_eq!(
            p.placed_bounds(&Placement {
                x: 500.0,
                y: 900.0,
                scale: 2.0,
                flip: false
            }),
            [460.0, 580.0, 120.0, 320.0]
        );
        assert_eq!(
            p.placed_bounds(&Placement {
                x: 500.0,
                y: 900.0,
                scale: 2.0,
                flip: true
            }),
            [420.0, 580.0, 120.0, 320.0]
        );
    }

    #[test]
    fn pose_is_smoothed_between_frames_and_loop_wraps() {
        let d = |dx: f32| SlotPose {
            dx,
            ..SlotPose::default()
        };
        let p = Puppet::new(data(
            vec![frame(&[("torso", d(0.0))]), frame(&[("torso", d(10.0))])],
            true,
        ))
        .unwrap();
        let x = |t: f32| {
            let mut q = Vec::new();
            p.quads("a", t, &HOME, &mut q);
            q[0].corners[0][0]
        };
        assert!((x(0.05) - 105.0).abs() < 1e-3);
        // Второй кадр сглаживается обратно к первому, после полного круга всё повторяется.
        assert!((x(0.15) - 105.0).abs() < 1e-3);
        assert!((x(0.25) - 105.0).abs() < 1e-2);
        assert!((p.duration("a") - 0.2).abs() < 1e-6);
    }

    #[test]
    fn one_shot_animation_stops_on_last_frame() {
        let d = |dx: f32| SlotPose {
            dx,
            ..SlotPose::default()
        };
        let p = Puppet::new(data(
            vec![frame(&[("torso", d(0.0))]), frame(&[("torso", d(10.0))])],
            false,
        ))
        .unwrap();
        let mut q = Vec::new();
        p.quads("a", 99.0, &HOME, &mut q);
        assert!((q[0].corners[0][0] - 110.0).abs() < 1e-3);
    }

    #[test]
    fn frame_face_and_props_choose_parts() {
        let mut f = frame(&[]);
        f.face = "g".into();
        f.props = vec!["letter".into()];
        let p = Puppet::new(data(vec![f], true)).unwrap();
        let mut q = Vec::new();
        p.quads("a", 0.0, &HOME, &mut q);
        assert_eq!(q.iter().map(|x| x.part).collect::<Vec<_>>(), vec![0, 2, 3]);
    }

    #[test]
    fn unknown_animation_draws_nothing_and_bad_time_is_start() {
        let p = Puppet::new(data(vec![frame(&[])], true)).unwrap();
        let mut q = Vec::new();
        p.quads("net", 0.0, &HOME, &mut q);
        assert!(q.is_empty());
        p.quads("a", f32::NAN, &HOME, &mut q);
        assert_eq!(q.len(), 2);
        assert_eq!(p.duration("net"), 0.0);
    }

    #[test]
    fn bad_descriptions_are_refused() {
        let mut d = data(vec![frame(&[])], true);
        d.parts[1].parent = Some(9);
        assert!(Puppet::new(d).is_err());
        let mut d = data(vec![frame(&[])], true);
        d.parts[0].parent = Some(1);
        assert!(Puppet::new(d).is_err(), "круг родителей");
        assert!(Puppet::new(data(vec![], true)).is_err(), "нет кадров");
        let mut f = frame(&[]);
        f.face = "zzz".into();
        assert!(Puppet::new(data(vec![f], true)).is_err(), "нет лица");
        let mut d = data(vec![frame(&[])], true);
        d.fps = 0.0;
        assert!(Puppet::new(d).is_err());
        let mut d = data(vec![frame(&[])], true);
        d.parts.clear();
        assert!(Puppet::new(d).is_err());
    }

    #[test]
    fn pose_of_slot_without_parts_is_ignored() {
        let p = Puppet::new(data(vec![frame(&[("tail", rot(30.0))])], true));
        assert!(p.is_ok());
    }

    #[test]
    fn description_survives_json_round_trip_with_defaults() {
        let d = data(vec![frame(&[("torso", rot(15.0))])], true);
        let text = serde_json::to_string(&d).unwrap();
        assert_eq!(serde_json::from_str::<PuppetData>(&text).unwrap(), d);
        let sp: SlotPose = serde_json::from_str("{\"rot\": 5}").unwrap();
        assert_eq!(
            sp,
            SlotPose {
                rot: 5.0,
                ..SlotPose::default()
            }
        );
    }

    #[test]
    fn ready_pose_gives_the_same_picture_as_the_animation() {
        let turned = SlotPose {
            rot: 30.0,
            dx: 4.0,
            ..SlotPose::default()
        };
        let p = Puppet::new(data(vec![frame(&[]), frame(&[("torso", turned)])], true)).unwrap();
        let place = Placement {
            x: 300.0,
            y: 400.0,
            scale: 0.5,
            flip: true,
        };
        let (mut by_time, mut by_pose) = (Vec::new(), Vec::new());
        p.quads("a", 0.05, &place, &mut by_time);
        let pose = p.pose("a", 0.5).unwrap();
        p.quads_posed(&pose, &p.placing(&place), &mut by_pose);
        assert_eq!(by_time, by_pose);
        assert!(!by_pose.is_empty());
    }

    #[test]
    fn looped_pose_repeats_both_ways_and_the_other_kind_stops_at_its_ends() {
        let up = |dy| {
            let pose = SlotPose {
                dy,
                ..SlotPose::default()
            };
            frame(&[("torso", pose)])
        };
        let frames = || vec![up(0.0), up(10.0), up(20.0)];
        let dy = |p: &Puppet, f: f32| {
            let mut pose = p.pose("a", f).unwrap();
            p.slot_mut(&mut pose, "torso").unwrap().dy
        };
        let looped = Puppet::new(data(frames(), true)).unwrap();
        assert_eq!(dy(&looped, 0.0), 0.0);
        assert_eq!(dy(&looped, 1.0), 10.0);
        assert_eq!(dy(&looped, 3.0), 0.0, "за последним кадром снова первый");
        assert_eq!(dy(&looped, -1.0), 20.0);
        assert_eq!(dy(&looped, 2.5), 10.0, "между последним и первым");
        let once = Puppet::new(data(frames(), false)).unwrap();
        assert_eq!(dy(&once, -1.0), 0.0);
        assert_eq!(dy(&once, 99.0), 20.0, "за последним кадром стоит последний");
        assert!(once.pose("net", 0.0).is_none());
    }

    #[test]
    fn mix_starts_at_one_pose_and_ends_at_the_other() {
        let far = SlotPose {
            rot: 40.0,
            sx: 2.0,
            ..SlotPose::default()
        };
        let mut second = frame(&[("torso", far)]);
        second.face = "g".into();
        let p = Puppet::new(data(vec![frame(&[]), second], true)).unwrap();
        let (a, b) = (p.pose("a", 0.0).unwrap(), p.pose("a", 1.0).unwrap());
        assert_eq!(Pose::mix(&a, &b, 0.0), a);
        assert_eq!(Pose::mix(&a, &b, 1.0), b);
        assert_eq!(Pose::mix(&a, &b, -5.0), a);
        assert_eq!(Pose::mix(&a, &b, 5.0), b);
        let mut half = Pose::mix(&a, &b, 0.5);
        assert_eq!(half.face, "f", "лицо меняется после середины");
        let torso = p.slot_mut(&mut half, "torso").unwrap();
        assert_eq!((torso.rot, torso.sx), (20.0, 1.5));
        assert!(p.slot_mut(&mut half, "tail").is_none());
    }

    #[test]
    fn point_of_a_part_follows_its_parent() {
        let p = Puppet::new(data(vec![frame(&[])], true)).unwrap();
        let mut pose = p.pose("a", 0.0).unwrap();
        // Голова 20×10 стоит в точке (100, 40), её середина (110, 45).
        let middle = |pose: &Pose, m: Affine| p.point_of("head", [0.5, 0.5], pose, &m).unwrap();
        assert_eq!(middle(&pose, Affine::IDENTITY), [110.0, 45.0]);
        p.slot_mut(&mut pose, "torso").unwrap().dx = 7.0;
        assert_eq!(middle(&pose, Affine::scale(2.0, 1.0)), [234.0, 45.0]);
        assert!(p
            .point_of("tail", [0.0, 0.0], &pose, &Affine::IDENTITY)
            .is_none());
    }

    #[test]
    fn rotation_goes_clockwise_on_the_screen() {
        let [x, y] = Affine::rotate(std::f32::consts::FRAC_PI_2).apply(1.0, 0.0);
        assert!(
            x.abs() < 1e-6 && (y - 1.0).abs() < 1e-6,
            "вправо стало вниз"
        );
    }
}
