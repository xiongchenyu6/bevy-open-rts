//! Models of units, buildings and things on the battlefield: the file format of
//! `tools/art/pack.py`, and where the moving parts of a model are. `figure.rs` draws them.

use bevy::{
    asset::{AssetLoader, LoadContext, RenderAssetUsages, io::Reader},
    image::{CompressedImageFormats, ImageSampler, ImageSamplerDescriptor, ImageType},
    mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues},
    render::render_resource::VertexFormat,
};
use serde::Deserialize;

use crate::*;

/// Part, flags and way along the belt in millimetres; on soldiers two bones, flags and the share
/// of the first bone.
pub(crate) const ATTRIBUTE_PART: MeshVertexAttribute =
    MeshVertexAttribute::new("Model_Part", 0x5254_5301, VertexFormat::Uint16x4);

/// How a part moves; numbers as in `tools/art/pack.py`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum PartKind {
    Body,
    Turret,
    Gun,
    Wheel,
    Steer,
    Track,
    Spin,
    Leg,
    Shin,
    Foot,
    Sway,
    Pump,
    Float,
    Door,
    Lid,
}

const PART_KINDS: [PartKind; 15] = [
    PartKind::Body,
    PartKind::Turret,
    PartKind::Gun,
    PartKind::Wheel,
    PartKind::Steer,
    PartKind::Track,
    PartKind::Spin,
    PartKind::Leg,
    PartKind::Shin,
    PartKind::Foot,
    PartKind::Sway,
    PartKind::Pump,
    PartKind::Float,
    PartKind::Door,
    PartKind::Lid,
];

#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub(crate) kind: PartKind,
    pub(crate) parent: Option<usize>,
    pub(crate) pivot: Vec3,
    pub(crate) axis: Vec3,
    pub(crate) value: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MarkKind {
    Muzzle,
    Exhaust,
    Chimney,
    Smoke,
    Lamp,
    Dock,
    Exit,
    Pad,
    Spark,
}

/// A named point of a model, in the frame of the part or bone it belongs to.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Mark {
    pub(crate) kind: MarkKind,
    at: Vec3,
    part: usize,
    aim: Vec3,
}

#[derive(Asset, TypePath, Debug)]
pub(crate) struct Model {
    pub(crate) mesh: Handle<Mesh>,
    pub(crate) paint: Handle<Image>,
    pub(crate) surface: Handle<Image>,
    pub(crate) parts: Vec<Part>,
    /// Soldiers have bones in place of parts.
    pub(crate) bones: Option<Bones>,
    pub(crate) marks: Vec<Mark>,
    /// Largest distance of anything from the middle.
    pub(crate) radius: f32,
    pub(crate) height: f32,
}

/// Where the moving parts of a figure are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pose {
    /// Against the body, to the left.
    pub(crate) turret: f32,
    pub(crate) gun: f32,
    /// 0..1
    pub(crate) recoil: f32,
    /// Seconds this thing has been working, moving or flying.
    pub(crate) work: f32,
    /// Way of the left and the right side over the ground.
    pub(crate) way: Vec2,
    pub(crate) steer: f32,
    /// Walking cycles.
    pub(crate) gait: f32,
    /// 0..1, doors and load.
    pub(crate) open: f32,
    /// What the bones do.
    pub(crate) bones: Between,
}

/// Whether a part is of this kind or is carried by one that is.
fn is_carried_by(parts: &[Part], mut index: usize, kind: PartKind) -> bool {
    loop {
        match parts[index].parent {
            _ if parts[index].kind == kind => return true,
            Some(parent) => index = parent,
            None => return false,
        }
    }
}

impl Model {
    /// Whether a part is the turret or is carried by it.
    pub(crate) fn is_upper(&self, index: usize) -> bool {
        is_carried_by(&self.parts, index, PartKind::Turret)
    }

    pub(crate) fn has(&self, kind: PartKind) -> bool {
        self.parts.iter().any(|part| part.kind == kind)
    }

    pub(crate) fn pivot(&self, kind: PartKind) -> Option<Vec3> {
        self.parts.iter().find(|p| p.kind == kind).map(|p| p.pivot)
    }

    pub(crate) fn marks(&self, kind: MarkKind) -> impl Iterator<Item = &Mark> {
        self.marks.iter().filter(move |mark| mark.kind == kind)
    }

    /// Place and direction of a mark in the frame of the figure.
    pub(crate) fn place(&self, mark: &Mark, pose: &Pose) -> (Vec3, Dir3) {
        let (mut at, mut aim) = (mark.at, mark.aim);
        if let Some(bones) = &self.bones {
            let (turn, shift) = bones.place(mark.part, pose);
            at = turn * at + shift;
            aim = turn * aim;
        }
        let mut next = Some(mark.part).filter(|_| self.bones.is_none());
        while let Some(part) = next.map(|index| &self.parts[index]) {
            // A part beside the middle line has a second half on the other side.
            let is_mirrored = part.pivot.x.abs() > 1e-4 && part.pivot.x * mark.at.x < 0.0;
            let pivot = if is_mirrored {
                part.pivot * Vec3::new(-1.0, 1.0, 1.0)
            } else {
                part.pivot
            };
            let (turn, shift) = part.motion(is_mirrored, pose);
            at = turn * (at - pivot) + pivot + shift;
            aim = turn * aim;
            next = part.parent;
        }
        (at, Dir3::new(aim).unwrap_or(Dir3::NEG_Z))
    }

    /// How far the guns point upwards before anybody lifts them.
    pub(crate) fn tilt(&self) -> f32 {
        let is_raised = |mark: &&Mark| {
            self.bones.is_none() && is_carried_by(&self.parts, mark.part, PartKind::Gun)
        };
        let muzzle = self.marks(MarkKind::Muzzle).find(is_raised);
        muzzle.map_or(0.0, |mark| mark.aim.normalize_or_zero().y.asin())
    }
}

impl Part {
    /// Turn and shift of the part in its own frame.
    /// The same rules as `pose_of` in `figure.wgsl` and `own` in `tools/art/motion.py`.
    fn motion(&self, is_mirrored: bool, pose: &Pose) -> (Quat, Vec3) {
        use std::f32::consts::TAU;
        let about = |angle: f32| Quat::from_axis_angle(self.axis.normalize_or(Vec3::Y), angle);
        match self.kind {
            PartKind::Turret => (about(pose.turret), Vec3::ZERO),
            PartKind::Gun => {
                let turn = about(pose.gun);
                (turn, turn * Vec3::Z * pose.recoil * self.value)
            }
            PartKind::Leg | PartKind::Shin | PartKind::Foot => {
                let half = if is_mirrored { 0.5 } else { 0.0 };
                let phase = (pose.gait + self.value + half) * TAU;
                let swing = 22f32.to_radians() * phase.sin();
                let bend = -38f32.to_radians() * phase.cos().max(0.0);
                let angle = match self.kind {
                    PartKind::Leg => swing,
                    PartKind::Shin => bend,
                    _ => -swing - bend,
                };
                (about(angle), Vec3::ZERO)
            }
            // Marks on parts that turn or slide all the time only need a rough place.
            _ => (Quat::IDENTITY, Vec3::ZERO),
        }
    }
}

#[derive(Deserialize)]
struct FilePart {
    kind: u8,
    parent: i32,
    pivot: Vec3,
    axis: Vec3,
    value: f32,
}

#[derive(Deserialize)]
struct Head {
    low: Vec3,
    size: Vec3,
    radius: f32,
    vertices: usize,
    indices: usize,
    wide: bool,
    pictures: [usize; 3],
    parts: Vec<FilePart>,
    bones: Option<BonesHead>,
    marks: Vec<Mark>,
}

#[derive(TypePath, Default)]
pub(crate) struct ModelLoader;

impl AssetLoader for ModelLoader {
    type Asset = Model;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        context: &mut LoadContext<'_>,
    ) -> Result<Model, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let file = ModelFile::read(&bytes)?;
        let head = &file.head;
        Ok(Model {
            mesh: context.add_labeled_asset("mesh", file.mesh()?),
            paint: context.add_labeled_asset("paint", file.paint()?),
            surface: context.add_labeled_asset("surface", file.surface()?),
            parts: head.parts()?,
            bones: head.bones.as_ref().map(|bones| bones.read(file.bones)),
            marks: head.marks.clone(),
            radius: head.radius,
            height: head.low.y + head.size.y,
        })
    }

    fn extensions(&self) -> &[&str] {
        &["model"]
    }
}

/// The parts of a `.model` file.
struct ModelFile<'a> {
    head: Head,
    vertices: &'a [u8],
    indices: &'a [u8],
    bones: &'a [u8],
    pictures: [&'a [u8]; 3],
}

const VERTEX_BYTES: usize = 20;

impl<'a> ModelFile<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self, BevyError> {
        let mut rest = bytes.strip_prefix(b"RTM1").ok_or("not a model file")?;
        let mut take = |count: usize| -> Result<&'a [u8], BevyError> {
            let (front, back) = rest
                .split_at_checked(count)
                .ok_or("model file is cut off")?;
            rest = back;
            Ok(front)
        };
        let length = u32::from_le_bytes(take(4)?.try_into()?) as usize;
        let head: Head = serde_json::from_slice(take(length)?)?;
        let vertices = take(head.vertices * VERTEX_BYTES)?;
        let indices = take(head.indices * if head.wide { 4 } else { 2 })?;
        let bones = take(head.bones.as_ref().map_or(0, BonesHead::bytes))?;
        let [paint, surface, mask] = head.pictures;
        let pictures = [take(paint)?, take(surface)?, take(mask)?];
        Ok(Self {
            head,
            vertices,
            indices,
            bones,
            pictures,
        })
    }

    fn mesh(&self) -> Result<Mesh, BevyError> {
        let count = self.head.vertices;
        let mut positions = Vec::with_capacity(count);
        let mut normals = Vec::with_capacity(count);
        let mut uvs = Vec::with_capacity(count);
        let mut parts = Vec::with_capacity(count);
        for vertex in self.vertices.chunks_exact(VERTEX_BYTES) {
            let number = |i: usize| u16::from_le_bytes([vertex[i * 2], vertex[i * 2 + 1]]);
            let unit = |i: usize| number(i) as f32 / 65535.0;
            let within = Vec3::new(unit(0), unit(1), unit(2));
            positions.push((self.head.low + within * self.head.size).to_array());
            normals.push(from_octahedron(unit(4) * 2.0 - 1.0, unit(5) * 2.0 - 1.0).to_array());
            uvs.push([unit(6), unit(7)]);
            parts.push([number(8), number(9), number(3), 0]);
        }
        let indices = if self.head.wide {
            let wide = self.indices.chunks_exact(4);
            Indices::U32(
                wide.map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    .collect(),
            )
        } else {
            let short = self.indices.chunks_exact(2);
            Indices::U16(short.map(|b| u16::from_le_bytes([b[0], b[1]])).collect())
        };
        Ok(Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(ATTRIBUTE_PART, VertexAttributeValues::Uint16x4(parts))
        .with_inserted_indices(indices))
    }

    fn picture(&self, index: usize) -> Result<Image, BevyError> {
        Ok(Image::from_buffer(
            self.pictures[index],
            ImageType::Extension("jpg"),
            CompressedImageFormats::NONE,
            index == 0,
            ImageSampler::Descriptor(ImageSamplerDescriptor {
                anisotropy_clamp: 4,
                ..ImageSamplerDescriptor::linear()
            }),
            RenderAssetUsages::RENDER_WORLD,
        )?)
    }

    /// The paint with the share of team colour in the fourth channel.
    fn paint(&self) -> Result<Image, BevyError> {
        let mut paint = self.picture(0)?;
        let mask = self.picture(2)?;
        let (wide, narrow) = (paint.width() as usize, mask.width() as usize);
        let mask = pixels_of(&mask)?;
        for (i, pixel) in pixels(&mut paint)?.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % wide * narrow / wide, i / wide * narrow / wide);
            pixel[3] = mask[(y * narrow + x) * 4];
        }
        add_smaller_copies(&mut paint, true)?;
        Ok(paint)
    }

    /// Roughness, metal and shade with the glow in the fourth channel.
    fn surface(&self) -> Result<Image, BevyError> {
        let mut surface = self.picture(1)?;
        let mask = self.picture(2)?;
        for (pixel, mask) in pixels(&mut surface)?
            .chunks_exact_mut(4)
            .zip(pixels_of(&mask)?.chunks_exact(4))
        {
            pixel[3] = mask[1];
        }
        add_smaller_copies(&mut surface, false)?;
        Ok(surface)
    }
}

fn pixels(image: &mut Image) -> Result<&mut Vec<u8>, BevyError> {
    image
        .data
        .as_mut()
        .ok_or_else(|| "picture without pixels".into())
}

fn pixels_of(image: &Image) -> Result<&Vec<u8>, BevyError> {
    image
        .data
        .as_ref()
        .ok_or_else(|| "picture without pixels".into())
}

/// Gives a square picture its full chain of smaller copies.
fn add_smaller_copies(image: &mut Image, colour: bool) -> Result<(), BevyError> {
    let mut side = image.width() as usize;
    if side != image.height() as usize || !side.is_multiple_of(64) {
        return Err(format!("picture of {} x {} pixels", image.width(), image.height()).into());
    }
    let all = pixels(image)?;
    let mut level = all.clone();
    let mut count = 1;
    while side > 1 && side.is_multiple_of(2) {
        level = halved(&level, side, colour);
        side /= 2;
        all.extend_from_slice(&level);
        count += 1;
    }
    image.texture_descriptor.mip_level_count = count;
    Ok(())
}

/// Unfolds the octahedron into which `tools/art/pack.py` folds the directions.
fn from_octahedron(x: f32, z: f32) -> Vec3 {
    let y = 1.0 - x.abs() - z.abs();
    let (x, z) = if y < 0.0 {
        ((1.0 - z.abs()) * x.signum(), (1.0 - x.abs()) * z.signum())
    } else {
        (x, z)
    };
    Vec3::new(x, y, z).normalize()
}

impl Head {
    fn parts(&self) -> Result<Vec<Part>, BevyError> {
        let of = |part: &FilePart| {
            Some(Part {
                kind: *PART_KINDS.get(part.kind as usize)?,
                parent: usize::try_from(part.parent).ok(),
                pivot: part.pivot,
                axis: part.axis,
                value: part.value,
            })
        };
        let parts = self.parts.iter().map(of).collect::<Option<Vec<_>>>();
        parts.ok_or_else(|| "unknown kind of part".into())
    }
}

#[cfg(test)]
pub(crate) fn corners_of(name: &str) -> Vec<Vec3> {
    testing::Shape::load(name).corners
}

#[cfg(test)]
mod testing {
    use super::*;

    /// A model of `assets/units/` without its pictures.
    pub(super) struct Shape {
        pub(super) corners: Vec<Vec3>,
        /// The part of each corner.
        pub(super) part: Vec<usize>,
        pub(super) parts: Vec<Part>,
        pub(super) bones: Option<Bones>,
        pub(super) marks: Vec<Mark>,
    }

    pub(super) fn path_of(name: &str) -> String {
        format!("{}/assets/units/{name}.model", env!("CARGO_MANIFEST_DIR"))
    }

    impl Shape {
        pub(super) fn load(name: &str) -> Self {
            let path = path_of(name);
            let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
            let file = ModelFile::read(&bytes).unwrap();
            let mesh = file.mesh().unwrap();
            let Some(VertexAttributeValues::Float32x3(places)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("{path}: no positions");
            };
            let Some(VertexAttributeValues::Uint16x4(parts)) = mesh.attribute(ATTRIBUTE_PART)
            else {
                panic!("{path}: no parts");
            };
            Self {
                corners: places
                    .iter()
                    .map(|place| Vec3::from_array(*place))
                    .collect(),
                part: parts.iter().map(|part| part[0] as usize).collect(),
                parts: file.head.parts().unwrap(),
                bones: file.head.bones.as_ref().map(|head| head.read(file.bones)),
                marks: file.head.marks.clone(),
            }
        }

        /// What stands at the height of other bodies, without guns that reach over them.
        pub(super) fn walls(&self) -> impl Iterator<Item = Vec3> {
            (self.corners.iter().zip(&self.part))
                .filter(|(corner, _)| (0.25..2.2).contains(&corner.y))
                .filter(|(_, part)| {
                    ![PartKind::Turret, PartKind::Gun, PartKind::Spin]
                        .iter()
                        .any(|kind| is_carried_by(&self.parts, **part, *kind))
                })
                .map(|(corner, _)| *corner)
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::vec2;

    use super::{testing::Shape, *};

    /// Every vehicle, aircraft and building in the look of every faction that has it.
    fn bodies() -> Vec<(&'static registry::EntityDef, &'static str)> {
        let mut bodies = (registry::ENTITY_DEFS.iter())
            .filter(|def| def.armour != registry::Armour::Infantry)
            .flat_map(|def| SkirmishFaction::ALL.map(|faction| (def, faction)))
            .filter_map(|(def, faction)| {
                Some((def, registry::appearance(def.id, Some(faction))?.model))
            })
            .collect::<Vec<_>>();
        bodies.sort_by_key(|(_, model)| *model);
        bodies.dedup_by_key(|(_, model)| *model);
        bodies
    }

    #[test]
    fn bodies_take_the_room_that_they_show() {
        let mut wrong = Vec::new();
        for (def, model) in bodies() {
            let body = Footprint::of(def);
            let outline = body.plot(&Transform::IDENTITY);
            let (mut out, mut half) = (f32::NEG_INFINITY, Vec2::ZERO);
            for corner in Shape::load(model).walls() {
                out = out.max(outline.gap(corner));
                half = half.max(corner.xz().abs());
            }
            let spare = (vec2(body.half_width(), body.half_length()) - half).max_element();
            // Aircraft are above everybody else.
            let slack = if def.domain == registry::MoveDomain::Air {
                0.45
            } else {
                0.16
            };
            if out > slack || spare > 0.45 {
                wrong.push(format!(
                    "{model}: {out:.2} m outside, {spare:.2} m to spare, {half}"
                ));
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    #[test]
    fn guns_turn_by_themselves_where_the_model_has_a_turret() {
        let mut wrong = Vec::new();
        for (def, model) in bodies() {
            let has_turret = Shape::load(model)
                .parts
                .iter()
                .any(|p| p.kind == PartKind::Turret);
            let is_bunker = def.garrison_capacity > 0;
            if def.weapon.is_some() && !is_bunker && has_turret != def.has_turret {
                wrong.push(format!("{} {model}: turret {has_turret}", def.id));
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    #[test]
    fn everything_has_a_model_and_no_model_is_left_over() {
        let mut names = [None]
            .into_iter()
            .chain(SkirmishFaction::ALL.map(Some))
            .flat_map(registry::models_of)
            .map(str::to_string)
            .chain((1..=3).flat_map(|i| [format!("ne_ore_{i}"), format!("ne_crystal_{i}")]))
            .chain(["ne_crate".to_string()])
            .collect::<Vec<_>>();
        for map in SKIRMISH_MAPS.iter() {
            let spec = TerrainField::new(map.terrain);
            names.extend(
                spec.spec()
                    .relics
                    .iter()
                    .map(|relic| relic.model.to_string()),
            );
        }
        names.sort();
        names.dedup();
        let folder = std::fs::read_dir(format!("{}/assets/units", env!("CARGO_MANIFEST_DIR")));
        let mut files = folder
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter_map(|name| name.strip_suffix(".model").map(str::to_string))
            .collect::<Vec<_>>();
        files.sort();
        assert_eq!(names, files);
    }

    #[test]
    fn soldiers_can_do_everything_and_aim_straight_ahead() {
        let soldiers = (registry::ENTITY_DEFS.iter())
            .filter(|def| def.armour == registry::Armour::Infantry)
            .flat_map(|def| SkirmishFaction::ALL.map(|faction| (def.id, faction)))
            .filter_map(|(id, faction)| registry::appearance(id, Some(faction)));
        for soldier in soldiers {
            let shape = Shape::load(soldier.model);
            let bones = shape.bones.expect("a soldier has bones");
            for stance in [
                Stance::Idle,
                Stance::Run,
                Stance::Aim,
                Stance::FallTurning,
                Stance::FallBackwards,
                Stance::Collapse,
            ] {
                assert!(
                    bones.clip(stance).is_some(),
                    "{}: {stance:?}",
                    soldier.model
                );
            }
            let pose = Pose {
                bones: bones.clip(Stance::Aim).unwrap().at(0.0),
                ..default()
            };
            let muzzle = &shape.marks[0];
            let (turn, shift) = bones.place(muzzle.part, &pose);
            let (at, aim) = (turn * muzzle.at + shift, turn * muzzle.aim);
            assert!(aim.dot(Vec3::NEG_Z) > 0.97, "{}: {aim}", soldier.model);
            assert!((0.7..1.4).contains(&at.y), "{}: {at}", soldier.model);
            assert!(at.z < -0.4, "{}: {at}", soldier.model);
        }
    }
}
