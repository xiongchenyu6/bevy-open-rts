//! How the interface looks: colours, letters, plates and pictures. Screens only name what they
//! want; the systems here fetch fonts, materials and pieces of picture sheets for it.

use std::collections::HashSet;

use bevy::{
    image::ImageSampler,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    text::EditableText,
};

use super::*;

/// Colours of the interface.
pub(crate) mod ink {
    use bevy::prelude::Color;

    pub(crate) const TEXT: Color = Color::srgb(0.90, 0.91, 0.89);
    pub(crate) const MUTED: Color = Color::srgb(0.58, 0.64, 0.68);
    pub(crate) const FAINT: Color = Color::srgb(0.36, 0.41, 0.45);
    pub(crate) const GOLD: Color = Color::srgb(1.0, 0.76, 0.30);
    pub(crate) const CRYSTAL: Color = Color::srgb(0.96, 0.45, 0.80);
    pub(crate) const POWER: Color = Color::srgb(0.45, 0.85, 1.0);
    pub(crate) const GOOD: Color = Color::srgb(0.47, 0.88, 0.45);
    pub(crate) const BAD: Color = Color::srgb(1.0, 0.40, 0.30);
}

/// The light of a faction in the interface.
pub(crate) fn accent(faction: Option<SkirmishFaction>) -> Color {
    match faction {
        Some(SkirmishFaction::Alliance) => Color::srgb(0.32, 0.76, 1.0),
        Some(SkirmishFaction::Demon) => Color::srgb(1.0, 0.45, 0.16),
        Some(SkirmishFaction::Chaos) => Color::srgb(0.76, 0.44, 1.0),
        None => ink::GOLD,
    }
}

/// How large and how strong a text is written.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Text, TextFont, TextColor)]
pub(crate) enum Letters {
    /// Headlines, in capitals.
    Title(f32),
    /// Names, numbers and buttons.
    Strong(f32),
    Plain(f32),
}

/// Strong letters of this size for a line that is typed.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(EditableText)]
pub(crate) struct Typed(pub(crate) f32);

pub(crate) fn words(text: impl Into<String>, letters: Letters, colour: Color) -> impl Bundle {
    (Text::new(text), letters, TextColor(colour))
}

/// The strong face, the plain one, and the one with the Chinese signs.
pub(crate) const FONTS: [&str; 3] = [
    "fonts/BarlowCondensed-SemiBold.ttf",
    "fonts/BarlowCondensed-Medium.ttf",
    UI_FONT_PATH,
];
/// Has all common Chinese signs, and other alphabets. It is large, and comes when a player has a
/// name that needs it.
pub(crate) const NAMES_FONT_PATH: &str = "names/wqy-microhei-names.ttf";

#[derive(Resource)]
struct Fonts {
    strong: Handle<Font>,
    plain: Handle<Font>,
    /// For Chinese. It has the signs in `known`, which are those that the game uses.
    wide: Handle<Font>,
    known: HashSet<char>,
    names: Option<Handle<Font>>,
}

/// Signs that the narrow faces have.
fn is_narrow_sign(sign: char) -> bool {
    sign < '\u{180}' || ('\u{2000}'..'\u{2e80}').contains(&sign)
}

impl Fonts {
    /// The face for a text and the size in which it looks as large as `letters` ask for.
    fn face(
        &mut self,
        letters: Letters,
        text: &str,
        server: &AssetServer,
    ) -> (Handle<Font>, FontSize) {
        let (face, size) = match letters {
            Letters::Title(size) | Letters::Strong(size) => (&self.strong, size),
            Letters::Plain(size) => (&self.plain, size),
        };
        if text.chars().all(is_narrow_sign) {
            return (face.clone(), FontSize::Px(size));
        }
        let is_known = |sign: char| is_narrow_sign(sign) || self.known.contains(&sign);
        let face = if self.known.is_empty() || text.chars().all(is_known) {
            &self.wide
        } else {
            &*self
                .names
                .get_or_insert_with(|| server.load(NAMES_FONT_PATH))
        };
        (face.clone(), FontSize::Px(size * 0.86))
    }
}

/// The signs that a font file has a shape for, from its map of the first 65536 signs.
pub(crate) fn signs_in(font: &[u8]) -> HashSet<char> {
    let short = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]) as usize;
    let long = |at: usize| short(at) << 16 | short(at + 2);
    let mut tables = (0..short(4)).map(|i| 12 + i * 16);
    let map = tables.find(|at| &font[*at..at + 4] == b"cmap");
    let map = long(map.expect("a font has a map of signs") + 8);
    let mut kinds = (0..short(map + 2)).map(|i| map + long(map + 4 + i * 8 + 4));
    let ranges = kinds
        .find(|at| short(*at) == 4)
        .expect("the map has ranges");
    let count = short(ranges + 6) / 2;
    let (ends, starts) = (ranges + 14, ranges + 16 + count * 2);
    (0..count)
        .flat_map(|i| short(starts + i * 2)..=short(ends + i * 2))
        .filter_map(|code| char::from_u32(code as u32))
        .collect()
}

/// Notes what the font of the game has as soon as it is there.
fn learn_signs(fonts: Option<ResMut<Fonts>>, files: Res<Assets<Font>>) {
    if let Some(mut fonts) = fonts
        && fonts.known.is_empty()
        && let Some(file) = files.get(&fonts.wide)
    {
        fonts.known = signs_in(file.data.as_ref());
    }
}

fn set_letters(
    server: Res<AssetServer>,
    mut fonts: ResMut<Fonts>,
    mut texts: Query<
        (&Letters, &Text, &mut TextFont),
        (Or<(Changed<Letters>, Changed<Text>)>, Without<Typed>),
    >,
    mut lines: Query<(&Typed, &EditableText, &mut TextFont)>,
) {
    let set = |font: &mut Mut<TextFont>, (face, size): (Handle<Font>, FontSize)| {
        let face = FontSource::Handle(face);
        if font.font != face || font.font_size != size {
            font.font = face;
            font.font_size = size;
        }
    };
    for (letters, text, mut font) in &mut texts {
        set(&mut font, fonts.face(*letters, text, &server));
    }
    for (typed, line, mut font) in &mut lines {
        let letters = Letters::Strong(typed.0);
        let line = line.value().to_string();
        set(&mut font, fonts.face(letters, &line, &server));
    }
}

/// What a plate is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PlateKind {
    /// A part of the battle interface.
    Panel,
    /// A page of the menus.
    Page,
    /// A box within a panel or a page.
    Well,
    /// Something to press.
    Button,
    /// The button that matters most on a page.
    Call,
    /// The frame around a picture that can be pressed.
    Cell,
    Tip,
}

/// The body of a piece of the interface. `lights` is the colour that lit plates have.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plate {
    pub(crate) kind: PlateKind,
    /// How it lies under the pointer.
    pub(crate) touch: Touch,
    pub(crate) is_lit: bool,
    pub(crate) is_off: bool,
    pub(crate) light: Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Touch {
    #[default]
    None,
    Hovered,
    Pressed,
}

impl Plate {
    pub(crate) fn new(kind: PlateKind) -> Self {
        let touch = Touch::None;
        Self {
            kind,
            touch,
            is_lit: false,
            is_off: false,
            light: ink::GOLD,
        }
    }

    pub(crate) fn lit(mut self, is_lit: bool) -> Self {
        self.is_lit = is_lit;
        self
    }

    pub(crate) fn off(mut self, is_off: bool) -> Self {
        self.is_off = is_off;
        self
    }

    pub(crate) fn light(mut self, light: Color) -> Self {
        self.light = light;
        self
    }

    fn uniform(&self, scale: f32) -> PlateUniform {
        let steel = |light: f32, alpha: f32| {
            Color::srgba(0.115 * light, 0.145 * light, 0.175 * light, alpha)
                .to_linear()
                .to_vec4()
        };
        let rim = |light: f32, alpha: f32| {
            Color::srgba(0.36 * light, 0.42 * light, 0.47 * light, alpha)
                .to_linear()
                .to_vec4()
        };
        let light = self.light.to_linear().to_vec3();
        let touch = match self.touch {
            Touch::None => 0.0,
            Touch::Hovered => 1.0,
            Touch::Pressed => 1.6,
        };
        let pressed = f32::from(u8::from(self.touch == Touch::Pressed));
        let (top, bottom, edge, cuts, width) = match self.kind {
            PlateKind::Panel => (
                steel(1.25, 0.90),
                steel(0.72, 0.93),
                rim(0.85, 1.0),
                [7.0; 4],
                1.5,
            ),
            PlateKind::Page => (
                steel(1.05, 0.985),
                steel(0.60, 0.985),
                rim(0.80, 1.0),
                [16.0, 4.0, 16.0, 4.0],
                2.0,
            ),
            PlateKind::Well => (
                steel(0.45, 0.80),
                steel(0.62, 0.72),
                rim(0.45, 0.9),
                [4.0; 4],
                1.0,
            ),
            PlateKind::Button => (
                steel(1.95, 1.0),
                steel(1.20, 1.0),
                rim(1.10, 1.0),
                [6.0, 2.0, 6.0, 2.0],
                1.5,
            ),
            PlateKind::Call => {
                let face = |share: f32| (light * share).extend(1.0);
                (
                    face(0.52),
                    face(0.26),
                    (light * 0.95).extend(1.0),
                    [9.0, 3.0, 9.0, 3.0],
                    1.5,
                )
            }
            PlateKind::Cell => (
                steel(1.5, 0.96),
                steel(0.8, 0.96),
                rim(0.95, 1.0),
                [5.0; 4],
                1.5,
            ),
            PlateKind::Tip => (
                steel(0.70, 0.97),
                steel(0.50, 0.98),
                rim(0.85, 1.0),
                [6.0; 4],
                1.0,
            ),
        };
        let mut glow = light.extend(0.0);
        let mut edge = edge;
        if self.is_lit {
            glow.w = 0.42;
            edge = light.extend(1.0);
        }
        if self.is_off {
            glow.w = 0.0;
            edge = (edge.truncate() * 0.5).extend(edge.w);
        } else {
            glow.w += touch * 0.16;
            edge = (edge.truncate().lerp(light, touch * 0.35)).extend(edge.w);
        }
        let dim = if self.is_off { 0.6 } else { 1.0 };
        PlateUniform {
            top: (top.truncate() * dim).extend(top.w),
            bottom: (bottom.truncate() * dim).extend(bottom.w),
            rim: edge,
            glow,
            cuts: Vec4::from_array(cuts),
            shape: Vec4::new(pressed, width, 0.10, scale),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct PlateUniform {
    top: Vec4,
    bottom: Vec4,
    rim: Vec4,
    glow: Vec4,
    cuts: Vec4,
    shape: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct PlateMaterial {
    #[uniform(0)]
    plate: PlateUniform,
}

impl UiMaterial for PlateMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/plate.wgsl".into()
    }
}

/// Plates that look the same share their material.
#[derive(Resource, Default)]
struct PlateRack(Vec<(Plate, f32, Handle<PlateMaterial>)>);

fn cut_plates(
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    mut rack: ResMut<PlateRack>,
    mut materials: ResMut<Assets<PlateMaterial>>,
    plates: Query<(Entity, Ref<Plate>)>,
) {
    let scale_is_new = scale.is_changed();
    let scale = scale.0 * windows.single().map_or(1.0, |window| window.scale_factor());
    if scale_is_new {
        rack.0.retain(|(_, own, _)| *own == scale);
    }
    for (entity, plate) in &plates {
        if !plate.is_changed() && !scale_is_new {
            continue;
        }
        let known = rack
            .0
            .iter()
            .find(|(other, own, _)| *other == *plate && *own == scale);
        let material = known
            .map(|(.., material)| material.clone())
            .unwrap_or_else(|| {
                let material = materials.add(PlateMaterial {
                    plate: plate.uniform(scale),
                });
                rack.0.push((*plate, scale, material.clone()));
                material
            });
        commands.entity(entity).try_insert(MaterialNode(material));
    }
}

/// How much of a waiting time is left, drawn over a button like the hand of a clock.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Waiting(pub(crate) f32);

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct ClockMaterial {
    #[uniform(0)]
    wait: Vec4,
}

impl UiMaterial for ClockMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/clockface.wgsl".into()
    }
}

fn turn_clocks(
    mut commands: Commands,
    mut materials: ResMut<Assets<ClockMaterial>>,
    clocks: Query<(Entity, &Waiting, Option<&MaterialNode<ClockMaterial>>), Changed<Waiting>>,
) {
    for (entity, waiting, material) in &clocks {
        let wait = Vec4::new(waiting.0, 0.72, 0.0, 0.0);
        if let Some(mut material) = material.and_then(|own| materials.get_mut(&own.0)) {
            material.wait = wait;
            continue;
        }
        let material = materials.add(ClockMaterial { wait });
        commands.entity(entity).try_insert(MaterialNode(material));
    }
}

/// The picture of a model.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Cameo(pub(crate) &'static str);

/// The picture of a map from above.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct MapPlan(pub(crate) Id);

/// Sheets of pictures.
#[derive(Resource)]
struct Sheets {
    glyphs: Handle<Image>,
    cameos: Handle<Image>,
    maps: Handle<Image>,
}

fn cut_glyphs(
    mut commands: Commands,
    sheets: Res<Sheets>,
    glyphs: Query<(Entity, &GlyphIcon), Changed<GlyphIcon>>,
) {
    for (entity, icon) in &glyphs {
        commands.entity(entity).try_insert(ImageNode {
            image: sheets.glyphs.clone(),
            color: icon.colour,
            rect: Some(icon.glyph.place()),
            ..default()
        });
    }
}

fn cut_cameos(
    mut commands: Commands,
    sheets: Res<Sheets>,
    cameos: Query<(Entity, &Cameo, Option<&Faded>), Or<(Changed<Cameo>, Changed<Faded>)>>,
) {
    for (entity, cameo, faded) in &cameos {
        let light = if faded.is_some_and(|faded| faded.0) {
            0.32
        } else {
            1.0
        };
        commands.entity(entity).try_insert(ImageNode {
            image: sheets.cameos.clone(),
            color: Color::srgb(light, light, light),
            rect: Some(cameo_place(cameo.0)),
            ..default()
        });
    }
}

fn cut_maps(
    mut commands: Commands,
    sheets: Res<Sheets>,
    maps: Query<(Entity, &MapPlan), Changed<MapPlan>>,
) {
    for (entity, map) in &maps {
        commands.entity(entity).try_insert(ImageNode {
            image: sheets.maps.clone(),
            rect: Some(map_place(map.0)),
            ..default()
        });
    }
}

/// A picture of something that cannot be had now.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Faded(pub(crate) bool);

fn fetch_style(mut commands: Commands, assets: Res<AssetServer>, mut arrivals: ResMut<Arrivals>) {
    let [strong, plain, wide] = FONTS.map(|path| assets.load(path));
    let fonts = Fonts {
        strong,
        plain,
        wide,
        known: HashSet::new(),
        names: None,
    };
    let sheets = Sheets {
        glyphs: assets.load("ui/glyphs.png"),
        cameos: assets.load("ui/cameos.jpg"),
        maps: assets.load("ui/maps.jpg"),
    };
    for font in [&fonts.strong, &fonts.plain, &fonts.wide] {
        arrivals.expect(font);
    }
    for sheet in [&sheets.glyphs, &sheets.cameos, &sheets.maps] {
        arrivals.expect(sheet);
    }
    commands.insert_resource(fonts);
    commands.insert_resource(sheets);
}

/// So often the cells of all sheets can be halved.
const SHEET_LEVELS: u32 = 5;

/// Most pictures are drawn much smaller than they lie on their sheets, so the graphics card needs
/// smaller copies of these.
fn add_smaller_copies(
    mut arrived: MessageReader<AssetEvent<Image>>,
    sheets: Res<Sheets>,
    mut images: ResMut<Assets<Image>>,
) {
    for event in arrived.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        let all = [&sheets.glyphs, &sheets.cameos, &sheets.maps];
        if all.iter().all(|sheet| sheet.id() != *id) {
            continue;
        }
        let Some(mut sheet) = images.get_mut(*id) else {
            continue;
        };
        let mut width = sheet.width() as usize;
        let mut level = sheet.data.take().unwrap_or_default();
        let mut levels = level.clone();
        for _ in 1..SHEET_LEVELS {
            level = halved(&level, width, true);
            width /= 2;
            levels.extend_from_slice(&level);
        }
        sheet.data = Some(levels);
        sheet.texture_descriptor.mip_level_count = SHEET_LEVELS;
        sheet.sampler = ImageSampler::linear();
    }
}

pub(crate) struct StylePlugin;

impl Plugin for StylePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            UiMaterialPlugin::<PlateMaterial>::default(),
            UiMaterialPlugin::<ClockMaterial>::default(),
        ))
        .init_resource::<PlateRack>()
        .add_systems(Startup, fetch_style)
        .add_systems(Update, add_smaller_copies)
        .add_systems(
            PostUpdate,
            (
                (learn_signs, set_letters).chain(),
                cut_plates,
                turn_clocks,
                cut_glyphs,
                cut_cameos,
                cut_maps,
            )
                .before(bevy::ui::UiSystems::Prepare),
        );
    }
}
